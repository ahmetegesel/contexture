//! ctx unit search: the record entities of the active units, one unit, or every unit, in the
//! shared search syntax, its rows merged in the board's unit order. The scope is the active
//! listing's answer as before; the scope's documents are read in one group from the namespace
//! listing the scope asked for and matched here by the one exact line rule; the answer is today's
//! search rows. Nothing here reads a file, the clock, the environment, or a stream, and nothing
//! starts a program.

use std::collections::HashSet;

use crate::contract::{
    ident_valid, Answer, Bytes, Data, Decision, Fetched, Function, GroupAnswer, Key, Lacked,
    Landing, ListAnswer, Plan, ReadCall, Refusal, RefusalKind, SearchLine,
    ERR_CAPABILITY_UNSUPPORTED, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
};
use crate::job::{ListForm, Search};
use crate::model::{item_text, next_kind, Art, BlockKind};
use crate::store_rule::search::ExactMatcher;
use crate::text::{escape, q_join, split_text};

/// One shown result: its entity type, id, section, and snippet.
type Row = (Bytes, Bytes, Bytes, Bytes);

/// The block kind an artifact's part name reads as; none for the plain documents.
fn block(part: &[u8]) -> Option<BlockKind> {
    match part {
        b"backlog" => Some(BlockKind::Backlog),
        b"knowledge" => Some(BlockKind::Knowledge),
        b"journal" => Some(BlockKind::Journal),
        p if p.starts_with(b"lane/") && p.ends_with(b"/journal") => Some(BlockKind::LaneJournal),
        _ => None,
    }
}

/// The listed keys the search reads, in the listing's order: the unit's state and three parts,
/// and each lane's recipe, journal, and report under a lane whose name follows the identifier
/// rule. Every other key is not the record's.
fn artifacts(unit: &[u8], keys: &[Bytes]) -> Vec<(Bytes, Key)> {
    let uprefix = q_join(&[unit, b"/"]);
    let mut found = Vec::new();
    for key in keys {
        let Some(rel) = key.strip_prefix(uprefix.as_slice()) else {
            continue;
        };
        if matches!(rel, b"state" | b"backlog" | b"knowledge" | b"journal") {
            found.push((rel.to_vec(), Key::new(key.clone())));
        } else if let Some(rest) = rel.strip_prefix(b"lanes/") {
            let Some(slash) = rest.iter().position(|&c| c == b'/') else {
                continue;
            };
            let (lane, art) = (&rest[..slash], &rest[slash + 1..]);
            if !matches!(art, b"recipe" | b"journal" | b"report") || !ident_valid(lane) {
                continue;
            }
            found.push((q_join(&[b"lane/", lane, b"/", art]), Key::new(key.clone())));
        }
    }
    found
}

/// The lanes the artifacts hold, in their first listing order.
fn lanes(artifacts: &[(Bytes, Key)]) -> Vec<Bytes> {
    let mut out: Vec<Bytes> = Vec::new();
    for (part, _) in artifacts {
        let Some(rest) = part.strip_prefix(b"lane/") else {
            continue;
        };
        let Some(slash) = rest.iter().position(|&c| c == b'/') else {
            continue;
        };
        let lane = rest[..slash].to_vec();
        if !out.contains(&lane) {
            out.push(lane);
        }
    }
    out
}

fn find<'a>(arts: &'a [(Bytes, Art)], part: &[u8]) -> Option<&'a Art> {
    arts.iter()
        .find(|(p, _)| p.as_slice() == part)
        .map(|(_, a)| a)
}

/// The fetched values of a unit's listed artifacts, in the listing's order, each absent key
/// skipped and a key the data never answered told apart from one answered absent.
fn load_arts(found: &[(Bytes, Key)], data: &Data) -> Option<Vec<(Bytes, Art)>> {
    let mut arts: Vec<(Bytes, Art)> = Vec::new();
    for (part, key) in found {
        if let Fetched::Value(bytes) = data.value(key)? {
            arts.push((part.clone(), Art::value(true, bytes, block(part))));
        }
    }
    Some(arts)
}

/// The unit's matching rows in record order, the total of every matching entity and section and
/// the rows the limit lets through: backlog, knowledge, journal, then each lane's recipe, journal,
/// and report in its first listing order. The state is never searched.
fn scan(
    unit: &[u8],
    query: &[u8],
    entity: &[u8],
    limit: usize,
    found: &[(Bytes, Key)],
    arts: &[(Bytes, Art)],
) -> (usize, Vec<Row>) {
    let mut s = S {
        unit,
        matcher: ExactMatcher::new(query),
        entity,
        limit,
        total: 0,
        shown: Vec::new(),
        seen: HashSet::new(),
        cur_type: Vec::new(),
        cur_id: Vec::new(),
        section: Vec::new(),
        lane: Vec::new(),
    };
    for (part, section) in [
        (b"backlog".as_slice(), b"backlog".as_slice()),
        (b"knowledge".as_slice(), b"knowledge".as_slice()),
        (b"journal".as_slice(), b"journal".as_slice()),
    ] {
        s.start(section, b"");
        if let Some(art) = find(arts, part) {
            s.block(art);
        }
    }
    for lane in lanes(found) {
        for (part, section) in [
            (b"recipe".as_slice(), b"lane_recipe".as_slice()),
            (b"journal".as_slice(), b"lane_journal".as_slice()),
            (b"report".as_slice(), b"lane_report".as_slice()),
        ] {
            let key = q_join(&[b"lane/", &lane, b"/", part]);
            s.start(section, &lane);
            let Some(art) = find(arts, &key) else {
                continue;
            };
            if part == b"journal" {
                s.block(art);
            } else {
                s.text(&art.bytes());
            }
        }
    }
    (s.total, s.shown)
}

/// The scan's state: the unit, the exact line matcher, the entity filter, the limit, and the rows
/// and entity identities seen so far.
struct S<'a> {
    unit: &'a [u8],
    matcher: ExactMatcher,
    entity: &'a [u8],
    limit: usize,
    total: usize,
    shown: Vec<Row>,
    seen: HashSet<(Bytes, Bytes, Bytes)>,
    cur_type: Bytes,
    cur_id: Bytes,
    section: Bytes,
    lane: Bytes,
}

impl<'a> S<'a> {
    fn start(&mut self, section: &[u8], lane: &[u8]) {
        self.section = section.to_vec();
        self.lane = lane.to_vec();
        if lane.is_empty() {
            self.cur_type = b"session".to_vec();
            self.cur_id = self.unit.to_vec();
        } else {
            self.cur_type = b"lane".to_vec();
            self.cur_id = lane.to_vec();
        }
    }

    /// One block artifact's preamble and items, in record order.
    fn block(&mut self, art: &Art) {
        if let Some(p) = &art.preamble {
            self.text(p);
        }
        for i in 0..art.items.len() {
            let text = item_text(&art.items[i], next_kind(art, i));
            self.text(&text);
        }
    }

    fn line(&mut self, t: &[u8]) {
        if t.first() == Some(&b'@')
            && t.get(1)
                .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-')
        {
            let rest = &t[1..];
            let mut ws = rest.split(|&c| c == b' ' || c == b'\t');
            let ty = ws.next().unwrap_or_default();
            let mut id = ws.next().unwrap_or_default();
            if let Some(p) = id.iter().position(|&c| c == b'(') {
                id = &id[..p];
            }
            if ty == b"task" || ty == b"finding" {
                self.cur_type = ty.to_vec();
                self.cur_id = id.to_vec();
            } else if ty == b"entry" && !self.lane.is_empty() {
                self.cur_type = b"lane_entry".to_vec();
                self.cur_id = q_join(&[&self.lane, b"/", id]);
            } else if ty == b"entry" {
                self.cur_type = b"entry".to_vec();
                self.cur_id = id.to_vec();
            } else if ty == b"anchor" && self.lane.is_empty() {
                self.cur_type = b"session".to_vec();
                self.cur_id = self.unit.to_vec();
            }
        }
        if !self.matcher.matches(t) {
            return;
        }
        if self.entity != b"all" && self.entity != self.cur_type {
            return;
        }
        let k = (
            self.cur_type.clone(),
            self.cur_id.clone(),
            self.section.clone(),
        );
        if !self.seen.insert(k) {
            return;
        }
        self.total += 1;
        if self.limit > 0 && self.shown.len() >= self.limit {
            return;
        }
        let sn = self.matcher.snippet(t);
        self.shown.push((
            self.cur_type.clone(),
            self.cur_id.clone(),
            self.section.clone(),
            sn,
        ));
    }

    fn text(&mut self, text: &[u8]) {
        for t in split_text(text) {
            self.line(t);
        }
    }
}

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
