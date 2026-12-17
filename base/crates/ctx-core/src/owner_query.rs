//! The unit module's own exact search: the data program's `search.query` over one unit's
//! artifacts as the shared loop hands them in, its answer the record's data protocol. The rule is
//! the record's exact search: an ASCII case-insensitive substring of one line, a column-0 comment
//! never matching, one result per matching entity and section in record order, its snippet the
//! first matching line, every score 0. Nothing here reads a file, the clock, the environment, or a
//! stream, and nothing starts a program.

use std::collections::HashSet;

use crate::contract::{
    ident_valid, Answer, Bytes, Data, Decision, Fetched, Function, GroupAnswer, Key, Lacked,
    Landing, ListAnswer, Plan, ReadCall, Refusal, RefusalKind, ERR_CAPABILITY_UNSUPPORTED,
    ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
};
use crate::job::OwnerQuery;
use crate::model::{item_text, next_kind, Art, BlockKind};
use crate::text::{q_join, split_text};

/// One shown result: its entity type, id, section, and snippet.
type Row = (Bytes, Bytes, Bytes, Bytes);

/// The unit's key prefix: the listing its artifacts are found under.
fn prefix(unit: &[u8]) -> Key {
    Key::new(q_join(&[unit, b"/"]))
}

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

/// `search.query`'s decision: the mode it answers, the unit's identifier, its listing, one
/// single-key group per artifact in the listing's order (today's list then get-per-key reads),
/// the unit's existence from the listing's state key, and the query's non-blank check. The search
/// is a read: no plan carries a write.
pub fn decide_owner_query(job: &OwnerQuery, data: &Data) -> Decision {
    if job.mode != b"exact" {
        return Decision::refused(Refusal::new(
            Function::SearchQuery,
            ERR_CAPABILITY_UNSUPPORTED,
            RefusalKind::SearchModeUnsupported {
                mode: job.mode.clone(),
            },
        ));
    }
    if !ident_valid(&job.unit) {
        return Decision::refused(Refusal::new(
            Function::SearchQuery,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MalformedUnit {
                unit: job.unit.clone(),
            },
        ));
    }
    let under = prefix(&job.unit);
    let keys = match data.prefix(&under) {
        None => return Decision::Lacked(Lacked::Prefix { prefix: under }),
        Some(ListAnswer::Failed(f)) => {
            return Decision::refused(Refusal::unreadable(
                Function::SearchQuery,
                ReadCall::List,
                f.clone(),
            ))
        }
        Some(ListAnswer::Keys(keys)) => keys.clone(),
    };
    let found = artifacts(&job.unit, &keys);
    if !found.iter().any(|(part, _)| part == b"state") {
        return Decision::refused(Refusal::new(
            Function::SearchQuery,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::UnitNotFound {
                unit: job.unit.clone(),
            },
        ));
    }
    for (_, key) in &found {
        let group = vec![key.clone()];
        match data.group(&group) {
            None => return Decision::Lacked(Lacked::Group { keys: group }),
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
        return Decision::refused(Refusal::new(
            Function::SearchQuery,
            ERR_INVALID_ARGUMENT,
            RefusalKind::SearchQueryEmpty,
        ));
    }
    Decision::Planned(Plan::read())
}

/// `search.query`'s answer: the unit's artifacts scanned in record order, then each lane's
/// recipe, journal, and report, and the data protocol's bytes. The state is read and never
/// searched.
pub fn answer_owner_query(
    job: &OwnerQuery,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let under = prefix(&job.unit);
    let keys = match data.prefix(&under)? {
        ListAnswer::Keys(keys) => keys,
        ListAnswer::Failed(_) => return None,
    };
    let found = artifacts(&job.unit, keys);
    let mut arts: Vec<(Bytes, Art)> = Vec::new();
    for (part, key) in &found {
        if let Fetched::Value(bytes) = data.value(key)? {
            arts.push((part.clone(), Art::value(true, bytes, block(part))));
        }
    }
    let mut s = S {
        unit: &job.unit,
        q: job.query.iter().map(|c| c.to_ascii_lowercase()).collect(),
        entity: &job.entity,
        limit: job.limit,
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
        if let Some(art) = find(&arts, part) {
            s.block(art);
        }
    }
    for lane in lanes(&found) {
        for (part, section) in [
            (b"recipe".as_slice(), b"lane_recipe".as_slice()),
            (b"journal".as_slice(), b"lane_journal".as_slice()),
            (b"report".as_slice(), b"lane_report".as_slice()),
        ] {
            let key = q_join(&[b"lane/", &lane, b"/", part]);
            s.start(section, &lane);
            let Some(art) = find(&arts, &key) else {
                continue;
            };
            if part == b"journal" {
                s.block(art);
            } else {
                s.text(&art.bytes());
            }
        }
    }
    Some(Answer::OwnerQueried {
        wire: crate::wire::owner_query_wire(&job.unit, &job.query, s.total, &s.shown),
    })
}

/// The scan's state: the unit, the folded query, the entity filter, the limit, and the rows and
/// entity identities seen so far.
struct S<'a> {
    unit: &'a [u8],
    q: Vec<u8>,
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
        if t.first() == Some(&b'#') || !contains_ci(t, &self.q) {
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
        let sn = snippet(t);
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

fn snippet(t: &[u8]) -> Vec<u8> {
    let mut sn = t;
    while sn
        .first()
        .is_some_and(|&c| matches!(c, b' ' | b'\t' | b'\r' | b'\n'))
    {
        sn = &sn[1..];
    }
    while sn
        .last()
        .is_some_and(|&c| matches!(c, b' ' | b'\t' | b'\r' | b'\n'))
    {
        sn = &sn[..sn.len() - 1];
    }
    let mut i = 0;
    while i < sn.len() && (sn[i].is_ascii_uppercase() || sn[i] == b'_') {
        i += 1;
    }
    if i > 0 && sn.get(i) == Some(&b':') {
        let mut p = i + 1;
        while p < sn.len() && sn[p] == b' ' {
            p += 1;
        }
        sn = &sn[p..];
    }
    if sn.first() == Some(&b'"') && sn.last() == Some(&b'"') && sn.len() >= 2 {
        let mut s = &sn[1..sn.len() - 1];
        while s.first().is_some_and(|&c| c == b' ' || c == b'\t') {
            s = &s[1..];
        }
        while s.last().is_some_and(|&c| c == b' ' || c == b'\t') {
            s = &s[..s.len() - 1];
        }
        sn = s;
    }
    sn.to_vec()
}

fn contains_ci(hay: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    if hay.len() < needle.len() {
        return false;
    }
    (0..=hay.len() - needle.len()).any(|i| {
        hay[i..i + needle.len()]
            .iter()
            .map(|c| c.to_ascii_lowercase())
            .eq(needle.iter().copied())
    })
}
