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
use crate::text::{is_space, jstr, jstr_opt, q_join};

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

/// One fetched lane artifact: the lane it belongs to, its artifact word, and its value.
struct LanePart {
    lane: Bytes,
    art: Bytes,
    value: Art,
}

/// The keys a lane create or record read: the state and, all lanes' artifacts or the named lane's,
/// found through today's one prefix listing. Every artifact part carries the lane its key names.
struct LaneRead {
    state: Option<Art>,
    parts: Vec<LanePart>,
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
    let mut found: Vec<(Bytes, Bytes, Key)> = Vec::new();
    let mut names: Vec<Bytes> = Vec::new();
    for k in keys {
        let Some(rel) = k.strip_prefix(prefix.as_bytes()) else {
            continue;
        };
        if rel == b"state" {
            found.push((Vec::new(), b"state".to_vec(), key(unit.as_bytes(), rel)));
            continue;
        }
        let Some((name, art)) = lane_rel(rel) else {
            continue;
        };
        if !names.iter().any(|n| n.as_slice() == name) {
            names.push(name.to_vec());
        }
        if all || lane == Some(name) {
            found.push((name.to_vec(), art.to_vec(), key(unit.as_bytes(), rel)));
        }
    }
    let mut read = LaneRead {
        state: None,
        parts: Vec::new(),
        names,
    };
    for (part_lane, part, k) in found {
        if part.as_slice() == b"state" {
            read.state = one(data, k, None, function)?;
        } else {
            let block = if part.as_slice() == b"journal" {
                Some(BlockKind::LaneJournal)
            } else {
                None
            };
            if let Some(a) = one(data, k, block, function)? {
                read.parts.push(LanePart {
                    lane: part_lane,
                    art: part,
                    value: a,
                });
            }
        }
    }
    Ok(read)
}

/// The journal a lane's fetched parts hold, when the round found it.
fn lane_journal<'a>(read: &'a LaneRead, lane: &[u8]) -> Option<&'a Art> {
    read.parts
        .iter()
        .find(|p| p.lane.as_slice() == lane && p.art.as_slice() == b"journal")
        .map(|p| &p.value)
}

/// The recipe a lane's fetched parts hold, when the round found it.
fn lane_recipe<'a>(read: &'a LaneRead, lane: &[u8]) -> Option<&'a Art> {
    read.parts
        .iter()
        .find(|p| p.lane.as_slice() == lane && p.art.as_slice() == b"recipe")
        .map(|p| &p.value)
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
        let journal = lane_journal(&read, &job.lane);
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
    let mut journal = lane_journal(&read, &job.lane)
        .cloned()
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

// ---------------------------------------------------------------- the report's shape

/// One line of a stored document without its carriage return, when it carries one.
fn line_body(line: &[u8]) -> &[u8] {
    line.strip_suffix(b"\r").unwrap_or(line)
}

/// Whether a line opens at the document's column 0: it holds a byte, and its first is neither a
/// space nor a tab.
fn at_column_zero(line: &[u8]) -> bool {
    line.first().is_some_and(|&c| c != b' ' && c != b'\t')
}

/// Whether a report section's name has the one shape ctx lane create admits and the report check
/// holds: the record's address rule, a first ASCII letter or digit, then ASCII letters, digits,
/// underscores, and dashes, so the name is the last segment of the section's address.
pub fn section_name_ok(name: &[u8]) -> bool {
    ident_valid(name)
}

/// The section a --report value of ctx lane create names: the bytes before the value's first blank
/// and two colons that end the value or that a blank follows. None when the value holds no such
/// separator: a name alone composes a recipe line that names no section, so create refuses it.
pub fn report_value_section(value: &[u8]) -> Option<&[u8]> {
    (0..value.len())
        .find(|&i| value[i..].starts_with(b" ::") && matches!(value.get(i + 3), None | Some(b' ')))
        .map(|i| &value[..i])
}

/// A section head as the section's address reads it, the one rule the report check and ctx unit
/// get's span reader share: the bytes before the line's first blank, a name of the one shape, then
/// one blank and two colons that end the line, its trailing blanks, tabs, and carriage returns
/// aside, or that a blank follows. The name comes back; the bytes after the two colons are the
/// section's own.
pub fn section_head(line: &[u8]) -> Option<&[u8]> {
    let mut t = line;
    while let Some((&c, rest)) = t.split_last() {
        if c != b' ' && c != b'\t' && c != b'\r' {
            break;
        }
        t = rest;
    }
    let end = t.iter().position(|&c| c == b' ')?;
    let after = &t[end..];
    (section_name_ok(&t[..end]) && (after == b" ::" || after.starts_with(b" :: ")))
        .then_some(&line[..end])
}

/// A recipe REPORT block's section line: exactly two spaces, then a section head.
fn recipe_section(line: &[u8]) -> Option<&[u8]> {
    section_head(line.strip_prefix(b"  ")?)
}

/// The section names a recipe's REPORT block holds, in first order, a repeated name counted once.
/// No REPORT block, or a block holding no section line, reads as no names.
fn report_sections(recipe: &[u8]) -> Vec<Bytes> {
    let mut names: Vec<Bytes> = Vec::new();
    let mut in_report = false;
    for raw in recipe.split(|&c| c == b'\n') {
        let line = line_body(raw);
        if at_column_zero(line) {
            if in_report {
                break;
            }
            in_report = line.starts_with(b"REPORT") && line.ends_with(b"::");
            continue;
        }
        if !in_report {
            continue;
        }
        if let Some(name) = recipe_section(line) {
            if !names.iter().any(|n| n.as_slice() == name) {
                names.push(name.to_vec());
            }
        }
    }
    names
}

/// One section the report body opens: its name and whether it holds content, on its own line after
/// the two colons or on an indented line before the next column-0 line.
struct BodySection<'a> {
    name: &'a [u8],
    content: bool,
}

/// The sections a report body opens at column 0 as section heads, in the body's order. An unnamed
/// section is read here and ignored by the check; a section's body runs until the next column-0
/// line.
fn body_sections(body: &[u8]) -> Vec<BodySection<'_>> {
    let lines: Vec<&[u8]> = body.split(|&c| c == b'\n').map(line_body).collect();
    let mut sections = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let Some(name) = section_head(line) else {
            i += 1;
            continue;
        };
        let mut content = line[name.len() + 3..].iter().any(|&c| !is_space(c));
        let mut j = i + 1;
        while j < lines.len() && !at_column_zero(lines[j]) {
            let next = lines[j];
            if !content {
                content = next
                    .strip_prefix(b"  ")
                    .is_some_and(|rest| rest.iter().any(|&c| !is_space(c)));
            }
            j += 1;
        }
        sections.push(BodySection { name, content });
        i = j;
    }
    sections
}

/// The stem of a family name, a name ending in `_N`; none for any other name.
fn family_stem(name: &[u8]) -> Option<&[u8]> {
    let stem = name.strip_suffix(b"_N")?;
    if stem.is_empty() {
        None
    } else {
        Some(stem)
    }
}

/// Whether a name's last head holds content, as the name's address reads the last head; none when
/// the body opens no section of that name.
fn last_content(name: &[u8], sections: &[BodySection<'_>]) -> Option<bool> {
    sections
        .iter()
        .rev()
        .find(|s| s.name == name)
        .map(|s| s.content)
}

/// Whether a family is met: one or more names of the stem and digits whose last head holds content.
fn family_met(stem: &[u8], sections: &[BodySection<'_>]) -> bool {
    sections.iter().any(|s| {
        s.name
            .strip_prefix(stem)
            .and_then(|rest| rest.strip_prefix(b"_"))
            .is_some_and(|digits| !digits.is_empty() && digits.iter().all(u8::is_ascii_digit))
            && last_content(s.name, sections) == Some(true)
    })
}

/// The recipe's names the body misses, then those it leaves empty, each in the recipe's order; a
/// name the body opens more than once is judged by its last head, the one its address reads.
fn report_gaps(names: &[Bytes], sections: &[BodySection<'_>]) -> (Vec<Bytes>, Vec<Bytes>) {
    let mut missing = Vec::new();
    let mut empty = Vec::new();
    for name in names {
        if let Some(stem) = family_stem(name) {
            if !family_met(stem, sections) {
                missing.push(name.clone());
            }
            continue;
        }
        match last_content(name, sections) {
            None => missing.push(name.clone()),
            Some(false) => empty.push(name.clone()),
            Some(true) => {}
        }
    }
    (missing, empty)
}

/// lane.write_report's decision: the unit's listing and open state, the lane present, the body's
/// rule against its lane's recipe, and the plan of the report body whole. The body arrives as the
/// caller gave it, the command line's normalized value or the data door's raw document; the core
/// refuses an empty body and a body that misses or empties its recipe's named sections, and the
/// recipe is the fetched round's own part, so no new storage read is made.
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
    if job.body.iter().all(|&c| is_space(c)) {
        return Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::LaneReportEmpty {
                lane: job.lane.clone(),
            },
        ));
    }
    if let Some(recipe) = lane_recipe(&read, &job.lane) {
        let names = report_sections(&recipe.bytes());
        if !names.is_empty() {
            let sections = body_sections(&job.body);
            let (missing, empty) = report_gaps(&names, &sections);
            if !missing.is_empty() || !empty.is_empty() {
                return Decision::refused(Refusal::new(
                    function,
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::LaneReportSections {
                        lane: job.lane.clone(),
                        missing,
                        empty,
                    },
                ));
            }
        }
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

#[cfg(test)]
mod tests {
    use super::{
        body_sections, recipe_section, report_gaps, report_sections, report_value_section,
        section_name_ok,
    };

    #[test]
    fn the_one_shape_is_a_letter_or_digit_then_letters_digits_underscores_and_dashes() {
        assert!(!section_name_ok(b""));
        for b in 0..=255u8 {
            assert_eq!(
                section_name_ok(&[b]),
                b.is_ascii_alphanumeric(),
                "first byte {b}"
            );
            assert_eq!(
                section_name_ok(&[b'a', b]),
                b.is_ascii_alphanumeric() || b == b'_' || b == b'-',
                "later byte {b}"
            );
        }
        assert!(section_name_ok(b"VERDICT"));
        assert!(section_name_ok(b"the-change_2"));
    }

    #[test]
    fn a_recipe_without_a_report_block_names_no_section() {
        assert!(report_sections(b"@recipe lane-1\nGOAL ::\n  the goal\n").is_empty());
    }

    #[test]
    fn a_report_block_naming_no_section_line_names_no_section() {
        assert!(report_sections(b"REPORT ::\n  the prose alone\nEND ::\n").is_empty());
    }

    #[test]
    fn report_sections_keep_first_order_and_drop_a_repeat() {
        let names = report_sections(b"REPORT ::\n  B :: x\n  A :: y\n  B :: z\nEND ::\n");
        assert_eq!(names, vec![b"B".to_vec(), b"A".to_vec()]);
    }

    #[test]
    fn a_section_line_takes_exactly_two_spaces_a_name_a_blank_and_two_colons() {
        let recipe = b"REPORT ::\n   A :: x\n  b :: x\n  C:: x\n  D  :: x\n  E :: x\nEND ::\n";
        assert_eq!(report_sections(recipe), vec![b"b".to_vec(), b"E".to_vec()]);
    }

    #[test]
    fn a_report_block_reads_every_name_lane_create_admits() {
        let recipe = b"REPORT ::\n  VERDICT :: x\n  the-change :: y\n  lower :: z\n  9th_pass :: w\n  Mixed-Case_2 ::\nEND ::\n";
        assert_eq!(
            report_sections(recipe),
            vec![
                b"VERDICT".to_vec(),
                b"the-change".to_vec(),
                b"lower".to_vec(),
                b"9th_pass".to_vec(),
                b"Mixed-Case_2".to_vec(),
            ]
        );
    }

    #[test]
    fn a_name_outside_the_create_shape_is_no_section_line() {
        let recipe = "REPORT ::\n  -lead :: x\n  _lead :: x\n  dot.name :: x\n  two words :: x\n  caf\u{e9} :: x\n  KEEP :: x\nEND ::\n";
        assert_eq!(report_sections(recipe.as_bytes()), vec![b"KEEP".to_vec()]);
    }

    #[test]
    fn the_fixed_lines_of_a_composed_report_block_are_never_read_as_sections() {
        let brief = crate::job::LaneBrief {
            goal: b"the goal".to_vec(),
            branch: b"the branch".to_vec(),
            writes: b"read only".to_vec(),
            rhythm: Vec::new(),
            substrate: Vec::new(),
            scope: vec![b"one step".to_vec()],
            report: vec![
                b"the-change :: what changed".to_vec(),
                b"lower :: the rest".to_vec(),
            ],
            refs: Vec::new(),
            tasks: Vec::new(),
            decisions: Vec::new(),
            facts: Vec::new(),
        };
        let recipe = crate::entry_text::lane_recipe(&brief, b"u1", b"lane-1");
        assert_eq!(
            report_sections(&recipe),
            vec![
                b"VERDICT".to_vec(),
                b"the-change".to_vec(),
                b"lower".to_vec()
            ]
        );
        let shell_era = b"REPORT (ctx lane report u1 lane-1, the body on stdin; self-sufficient: the dispatcher reads only the report) ::\n  @report lane-1\n  VERDICT: done, partial, or drifted, with one line why\n  calls :: each call\n  The report and the journal land no matter the outcome; return a short summary only.\n";
        assert_eq!(report_sections(shell_era), vec![b"calls".to_vec()]);
    }

    #[test]
    fn a_body_section_head_takes_every_name_lane_create_admits() {
        let sections =
            body_sections(b"the-change :: x\nlower ::\n  y\n9th_pass ::\n-lead :: z\n_x :: z\n");
        let content: Vec<(&[u8], bool)> = sections.iter().map(|s| (s.name, s.content)).collect();
        assert_eq!(
            content,
            vec![
                (&b"the-change"[..], true),
                (&b"lower"[..], true),
                (&b"9th_pass"[..], false),
            ]
        );
    }

    #[test]
    fn lowercase_and_dashed_names_are_held_missing_and_empty_as_capitals_are() {
        let names = vec![
            b"VERDICT".to_vec(),
            b"the-change".to_vec(),
            b"lower".to_vec(),
        ];
        let (missing, empty) = report_gaps(&names, &body_sections(b"VERDICT :: d\nlower ::\n"));
        assert_eq!(missing, vec![b"the-change".to_vec()]);
        assert_eq!(empty, vec![b"lower".to_vec()]);
        let (missing, empty) = report_gaps(
            &names,
            &body_sections(b"VERDICT :: d\nthe-change :: c\nlower ::\n  l\n"),
        );
        assert!(missing.is_empty() && empty.is_empty());
    }

    #[test]
    fn the_family_form_stays_a_name_ending_in_capital_n() {
        let names = vec![b"scene_N".to_vec(), b"SCENE_n".to_vec()];
        let (missing, empty) = report_gaps(&names, &body_sections(b"scene_3 :: x\nSCENE_n :: y\n"));
        assert!(missing.is_empty() && empty.is_empty());
        let (missing, _) = report_gaps(&names, &body_sections(b"scene :: x\nSCENE_1 :: y\n"));
        assert_eq!(missing, names);
    }

    #[test]
    fn a_crlf_recipe_reads_alike() {
        let recipe = b"REPORT ::\r\n  VERDICT :: why\r\nEND ::\r\n";
        assert_eq!(report_sections(recipe), vec![b"VERDICT".to_vec()]);
    }

    #[test]
    fn a_body_section_holds_content_on_its_line_or_indented_below_it() {
        let sections = body_sections(
            b"VERDICT :: x\nWHAT_LANDED ::\n  the files\nTHE_CHECK ::\n\n  the rules\n",
        );
        let content: Vec<(&[u8], bool)> = sections.iter().map(|s| (s.name, s.content)).collect();
        assert_eq!(
            content,
            vec![
                (&b"VERDICT"[..], true),
                (&b"WHAT_LANDED"[..], true),
                (&b"THE_CHECK"[..], true),
            ]
        );
    }

    #[test]
    fn a_body_section_with_nothing_before_the_next_head_is_empty() {
        let sections = body_sections(b"VERDICT ::\nNEXT :: x\n");
        assert_eq!(sections.len(), 2);
        assert!(!sections[0].content);
        assert!(sections[1].content);
    }

    #[test]
    fn unnamed_sections_are_read_and_ignored_by_the_gaps() {
        let names = vec![b"VERDICT".to_vec()];
        let sections = body_sections(b"EXTRA :: x\nVERDICT :: done\n");
        let (missing, empty) = report_gaps(&names, &sections);
        assert!(missing.is_empty() && empty.is_empty());
    }

    #[test]
    fn a_family_is_met_by_one_or_more_stem_digit_sections_with_content() {
        let names = vec![b"SCENARIO_N".to_vec()];
        let (missing, empty) = report_gaps(&names, &body_sections(b"SCENARIO_1 :: x\n"));
        assert!(missing.is_empty() && empty.is_empty());
        let (missing, empty) =
            report_gaps(&names, &body_sections(b"SCENARIO_1 ::\nSCENARIO_2 :: y\n"));
        assert!(missing.is_empty() && empty.is_empty());
        let (missing, empty) =
            report_gaps(&names, &body_sections(b"SCENARIO_1 ::\nSCENARIO :: y\n"));
        assert_eq!(missing, names);
        assert!(empty.is_empty());
        let (missing, empty) = report_gaps(&names, &body_sections(b"SCENARIO_N :: x\n"));
        assert_eq!(missing, names);
        assert!(empty.is_empty());
    }

    #[test]
    fn the_gaps_keep_the_recipes_order_and_tell_missing_from_empty() {
        let names = vec![b"A".to_vec(), b"B".to_vec(), b"C".to_vec(), b"D".to_vec()];
        let sections = body_sections(b"B ::\nD ::\nD :: filled\n");
        let (missing, empty) = report_gaps(&names, &sections);
        assert_eq!(missing, vec![b"A".to_vec(), b"C".to_vec()]);
        assert_eq!(empty, vec![b"B".to_vec()]);
    }

    #[test]
    fn a_head_takes_its_two_colons_at_the_line_end_or_before_a_blank() {
        for line in [
            &b"lower ::"[..],
            b"lower :: the rest",
            b"lower ::  two blanks",
            b"lower :: \t",
            b"lower ::\t",
            b"lower ::\r",
        ] {
            assert_eq!(super::section_head(line), Some(&b"lower"[..]), "{line:?}");
        }
        for line in [
            &b"lower ::the rest"[..],
            b"lower ::\tthe rest",
            b"lower :::",
            b"lower  :: x",
            b"lower\t:: x",
            b"lower",
        ] {
            assert_eq!(super::section_head(line), None, "{line:?}");
        }
    }

    #[test]
    fn a_body_head_is_read_as_the_sections_address_reads_it() {
        let sections =
            body_sections(b"VERDICT ::done\nlower ::\tthe rest\nkept ::  x\nend :: \t\nOK ::\r\n");
        let names: Vec<&[u8]> = sections.iter().map(|s| s.name).collect();
        assert_eq!(names, vec![&b"kept"[..], b"end", b"OK"]);
        let names = vec![b"VERDICT".to_vec(), b"lower".to_vec()];
        let (missing, empty) = report_gaps(
            &names,
            &body_sections(b"VERDICT ::done\nlower ::the rest\n"),
        );
        assert_eq!(missing, names);
        assert!(empty.is_empty());
    }

    #[test]
    fn a_glued_or_tabbed_recipe_line_names_no_section() {
        let recipe = b"REPORT ::\n  A ::x\n  B ::\tx\n  C ::\n  D :: x\n  E :: \t\nEND ::\n";
        assert_eq!(
            report_sections(recipe),
            vec![b"C".to_vec(), b"D".to_vec(), b"E".to_vec()]
        );
    }

    #[test]
    fn a_name_given_twice_is_judged_by_its_last_head() {
        let names = vec![b"lower".to_vec()];
        let (missing, empty) =
            report_gaps(&names, &body_sections(b"lower :: the rest\nlower ::\n"));
        assert!(missing.is_empty());
        assert_eq!(empty, names);
        let (missing, empty) =
            report_gaps(&names, &body_sections(b"lower ::\nlower :: the rest\n"));
        assert!(missing.is_empty() && empty.is_empty());
    }

    #[test]
    fn a_family_member_given_twice_is_judged_by_its_last_head() {
        let names = vec![b"SCENE_N".to_vec()];
        let (missing, empty) = report_gaps(&names, &body_sections(b"SCENE_1 :: a\nSCENE_1 ::\n"));
        assert_eq!(missing, names);
        assert!(empty.is_empty());
        let (missing, empty) = report_gaps(
            &names,
            &body_sections(b"SCENE_1 :: a\nSCENE_1 ::\nSCENE_2 :: b\n"),
        );
        assert!(missing.is_empty() && empty.is_empty());
        let (missing, empty) = report_gaps(&names, &body_sections(b"SCENE_1 ::\nSCENE_1 :: a\n"));
        assert!(missing.is_empty() && empty.is_empty());
    }

    #[test]
    fn a_report_value_names_its_section_before_its_separator_or_none() {
        let named: [(&[u8], &[u8]); 5] = [
            (b"FINDINGS :: each finding", b"FINDINGS"),
            (b"the-change ::", b"the-change"),
            (b"lower ::  two blanks", b"lower"),
            (b"A :: B :: C", b"A"),
            (b"CALLERS AND MORE :: x", b"CALLERS AND MORE"),
        ];
        for (value, name) in named {
            assert_eq!(report_value_section(value), Some(name), "{value:?}");
        }
        for value in [
            &b"FINDINGS"[..],
            b"findings",
            b"the-rest",
            b"A ::B",
            b"A ::\tB",
            b"A :::",
            b"",
        ] {
            assert_eq!(report_value_section(value), None, "{value:?}");
        }
    }

    #[test]
    fn every_report_value_create_admits_composes_a_line_the_check_reads_as_its_section() {
        for value in [
            &b"FINDINGS :: each finding"[..],
            b"the-change ::",
            b"lower ::  two blanks",
            b"A :: B :: C",
            b"X :: ",
        ] {
            let name = report_value_section(value).filter(|n| section_name_ok(n));
            assert!(name.is_some(), "{value:?}");
            let line = [&b"  "[..], value].concat();
            assert_eq!(recipe_section(&line), name, "{value:?}");
        }
    }
}
