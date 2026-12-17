//! session.refs_to: the referrers of a unit or a full address, the ref_sessions that name a
//! unit and every REF and REFS value that names it. The decision asks the whole namespace's
//! listing and each unit's state, then each unit of the scope for its prefix and each artifact;
//! the answer is today's referrers wire. Nothing here reads a file, the clock, the environment,
//! or a stream, and nothing starts a program.

use crate::contract::{
    ident_valid, Answer, Bytes, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing,
    ListAnswer, Plan, ReadCall, Refusal, RefusalKind, Unit, ERR_INVALID_ARGUMENT,
};
use crate::job::RefsTo;
use crate::model::{Art, BlockKind, State};
use crate::text::{jstr, q_join};

/// One refs-to row, and the transfer's one outside row.
pub(crate) struct Row {
    pub(crate) unit: Bytes,
    pub(crate) kind: &'static [u8],
    pub(crate) id: Bytes,
    pub(crate) reference: Bytes,
}

fn strip_quotes(v: &[u8]) -> Bytes {
    if v.len() >= 2 && v[0] == b'"' && v[v.len() - 1] == b'"' {
        return v[1..v.len() - 1].to_vec();
    }
    v.to_vec()
}

fn want(r: &[u8], target: &[u8]) -> bool {
    if !target.contains(&b'#') {
        return r.starts_with(&q_join(&[b"unit#", target, b"/"]));
    }
    if target.starts_with(b"file#") && r.starts_with(&q_join(&[target, b"#"])) {
        return true;
    }
    r == target || r.starts_with(&q_join(&[target, b"/"]))
}

/// The target's checks, at today's order: the target and one optional word, then a full address
/// or a unit name.
fn checked(job: &RefsTo) -> Result<bool, Decision> {
    let function = Function::SessionRefsTo;
    if job.target.is_empty() || job.args.len() > 1 {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RefsToTakesTarget,
        )));
    }
    let all = match job.args.first() {
        None => false,
        Some(a) if a == b"all" => true,
        Some(a) => {
            return Err(Decision::refused(Refusal::new(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::RefsToTakesAll {
                    argument: a.clone(),
                },
            )));
        }
    };
    if job.target.contains(&b'#') {
        return Ok(all);
    }
    if !ident_valid(&job.target) {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MalformedTarget {
                target: job.target.clone(),
            },
        )));
    }
    Ok(all)
}

/// The namespace's units, from the listing's keys under the state suffix.
pub(crate) fn unit_names(keys: &[Bytes]) -> Vec<Bytes> {
    let mut units: Vec<Bytes> = Vec::new();
    for k in keys {
        let Some(u) = k.strip_suffix(b"/state") else {
            continue;
        };
        if u.contains(&b'/') || !ident_valid(u) {
            continue;
        }
        if !units.iter().any(|x| x.as_slice() == u) {
            units.push(u.to_vec());
        }
    }
    units
}

/// The namespace's listing: the one prefix ask today's whole-namespace read made.
pub(crate) fn listing(data: &Data, function: Function) -> Result<Vec<Bytes>, Decision> {
    let prefix = Key::new(Vec::new());
    match data.prefix(&prefix) {
        None => Err(Decision::Lacked(Lacked::Prefix { prefix })),
        Some(ListAnswer::Failed(f)) => Err(Decision::refused(Refusal::unreadable(
            function,
            ReadCall::List,
            f.clone(),
        ))),
        Some(ListAnswer::Keys(keys)) => Ok(unit_names(keys)),
    }
}

/// One key as today's single get: its value, absent, or the storage's failed read refused, never
/// read as absent. `occurrence` reads a key today's code reads more than once, the referrers'
/// state.
pub(crate) fn one(
    data: &Data,
    key: Key,
    occurrence: usize,
    block: Option<BlockKind>,
    function: Function,
) -> Result<Option<Art>, Decision> {
    match data.group_at(std::slice::from_ref(&key), occurrence) {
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

/// One unit's state from its first read.
struct UnitState {
    unit: Bytes,
    state: Art,
}

/// One scope unit's artifacts as fetched: each part's name, its block, and its bytes, parsed only
/// by the answer, since the decision is run again from the top after every lack.
type Parts<'a> = Vec<(Bytes, Option<BlockKind>, &'a [u8])>;

/// The fetched round: every unit's state, the scope, and each scope unit's artifacts.
struct Gathered<'a> {
    units: Vec<UnitState>,
    arts: Vec<(Bytes, Parts<'a>)>,
}

/// A set of keys read in order, each a lone group at its occurrence, as today's single gets
/// read them: each answered key's bytes or its absence; the rest from the first key not asked
/// named at once as one lack; or the first failed read refused, never read as absent.
pub(crate) fn read_set<'a>(
    data: &'a Data,
    keys: &[(Key, usize)],
    function: Function,
) -> Result<Vec<Option<&'a [u8]>>, Decision> {
    let mut values = Vec::with_capacity(keys.len());
    for (i, (key, occurrence)) in keys.iter().enumerate() {
        match data.group_at(std::slice::from_ref(key), *occurrence) {
            None => {
                return Err(Decision::Lacked(Lacked::Groups {
                    groups: keys[i..].iter().map(|(k, _)| vec![k.clone()]).collect(),
                }))
            }
            Some(GroupAnswer::Failed(f)) => {
                return Err(Decision::refused(Refusal::unreadable(
                    function,
                    ReadCall::Get,
                    f.clone(),
                )))
            }
            Some(GroupAnswer::Keys(vals)) => values.push(vals.first().and_then(|v| v.as_deref())),
        }
    }
    Ok(values)
}

fn block_of(part: &[u8]) -> Option<BlockKind> {
    match part {
        b"backlog" => Some(BlockKind::Backlog),
        b"knowledge" => Some(BlockKind::Knowledge),
        b"journal" => Some(BlockKind::Journal),
        p if p.starts_with(b"lane/") && p.ends_with(b"/journal") => Some(BlockKind::LaneJournal),
        _ => None,
    }
}

fn gathered(data: &Data, all: bool) -> Result<Gathered<'_>, Decision> {
    let function = Function::SessionRefsTo;
    let candidates = listing(data, function)?;
    let state_keys: Vec<(Key, usize)> = candidates
        .iter()
        .map(|u| (Key::new(q_join(&[u, b"/state"])), 0))
        .collect();
    let states = read_set(data, &state_keys, function)?;
    let mut units = Vec::new();
    for (u, v) in candidates.iter().zip(states) {
        if let Some(v) = v {
            units.push(UnitState {
                unit: u.clone(),
                state: Art::value(true, v, None),
            });
        }
    }
    let scope: Vec<Bytes> = units
        .iter()
        .filter(|u| all || State::from_art(&u.state).active())
        .map(|u| u.unit.clone())
        .collect();
    let mut arts = Vec::new();
    for u in &scope {
        let prefix = Key::unit_prefix(&Unit::new(u).map_err(|_| {
            Decision::refused(Refusal::new(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::MalformedTarget { target: u.clone() },
            ))
        })?);
        let keys = match data.prefix(&prefix) {
            None => return Err(Decision::Lacked(Lacked::Prefix { prefix })),
            Some(ListAnswer::Failed(f)) => {
                return Err(Decision::refused(Refusal::unreadable(
                    function,
                    ReadCall::List,
                    f.clone(),
                )))
            }
            Some(ListAnswer::Keys(keys)) => keys,
        };
        let mut found: Vec<Bytes> = Vec::new();
        let mut set: Vec<(Key, usize)> = Vec::new();
        for k in keys {
            let Some(rel) = k.strip_prefix(prefix.as_bytes()) else {
                continue;
            };
            let part = if rel == b"state" || matches!(rel, b"backlog" | b"knowledge" | b"journal") {
                rel.to_vec()
            } else if let Some(rest) = rel.strip_prefix(b"lanes/") {
                let Some(slash) = rest.iter().position(|&c| c == b'/') else {
                    continue;
                };
                let (lane, art) = (&rest[..slash], &rest[slash + 1..]);
                if !matches!(art, b"recipe" | b"journal" | b"report") || !ident_valid(lane) {
                    continue;
                }
                q_join(&[b"lane/", lane, b"/", art])
            } else {
                continue;
            };
            set.push((Key::new(k.clone()), usize::from(part == b"state")));
            found.push(part);
        }
        let values = read_set(data, &set, function)?;
        let mut read = Vec::new();
        for (part, v) in found.into_iter().zip(values) {
            if let Some(v) = v {
                let block = block_of(&part);
                read.push((part, block, v));
            }
        }
        arts.push((u.clone(), read));
    }
    Ok(Gathered { units, arts })
}

fn part_rank(p: &[u8]) -> u8 {
    match p {
        b"state" => 0,
        b"backlog" => 1,
        b"journal" => 2,
        b"knowledge" => 3,
        _ => 4,
    }
}

/// One unit's rows over its artifacts, in today's part order.
pub(crate) fn refs_rows(u: &[u8], arts: &[(Bytes, Art)], target: &[u8]) -> Vec<Row> {
    let mut parts: Vec<&(Bytes, Art)> = arts.iter().collect();
    parts.sort_by(|a, b| {
        part_rank(&a.0)
            .cmp(&part_rank(&b.0))
            .then_with(|| a.0.cmp(&b.0))
    });
    let mut rows = Vec::new();
    for (part, art) in parts {
        let (kind, lane): (&'static [u8], Bytes) = match part.as_slice() {
            b"backlog" => (b"task", Vec::new()),
            b"journal" => (b"entry", Vec::new()),
            b"knowledge" => (b"finding", Vec::new()),
            p if p.starts_with(b"lane/") => {
                let rest = &p[5..];
                let Some(sl) = rest.iter().position(|&c| c == b'/') else {
                    continue;
                };
                let (l, a) = (&rest[..sl], &rest[sl + 1..]);
                match a {
                    b"journal" => (b"lane_entry", l.to_vec()),
                    b"recipe" => (b"lane_recipe", l.to_vec()),
                    _ => continue,
                }
            }
            _ => continue,
        };
        let mut id = Vec::new();
        let mut inrefs = false;
        for line in &art.lines {
            let t = line.body.as_slice();
            if kind == b"lane_recipe" {
                if t.first().is_some_and(|&c| c != b' ' && c != b'\t') {
                    inrefs = t.starts_with(b"REFS")
                        && t[4..].iter().all(|&c| c == b' ' || c == b'\t' || c == b':');
                    continue;
                }
                if t.starts_with(b"  TASKS:") || t.starts_with(b"  DECISIONS:") {
                    let v = t
                        .iter()
                        .position(|&c| c == b':')
                        .map(|p| &t[p + 1..])
                        .unwrap_or_default();
                    for item in v
                        .split(|&c| c == b',')
                        .map(|x| x.trim_ascii())
                        .filter(|x| !x.is_empty())
                    {
                        let w = item
                            .split(|&c| c == b' ' || c == b'\t')
                            .next()
                            .unwrap_or_default();
                        if want(w, target) {
                            rows.push(Row {
                                unit: u.to_vec(),
                                kind,
                                id: lane.clone(),
                                reference: w.to_vec(),
                            });
                        }
                    }
                    continue;
                }
                if inrefs && t.first().is_some_and(|&c| c == b' ' || c == b'\t') {
                    let w = t.trim_ascii_start();
                    let w = w
                        .split(|&c| c == b' ' || c == b'\t')
                        .next()
                        .unwrap_or_default();
                    if !w.is_empty() && want(w, target) {
                        rows.push(Row {
                            unit: u.to_vec(),
                            kind,
                            id: lane.clone(),
                            reference: w.to_vec(),
                        });
                    }
                }
                continue;
            }
            if t.starts_with(b"@task ") || t.starts_with(b"@entry ") || t.starts_with(b"@finding ")
            {
                let mut ws = t[1..]
                    .split(|&c| c == b' ' || c == b'\t')
                    .filter(|w| !w.is_empty());
                let _ty = ws.next().unwrap_or_default();
                let idw = ws.next().unwrap_or_default();
                id = if kind == b"lane_entry" {
                    q_join(&[&lane, b"/", idw])
                } else {
                    idw.to_vec()
                };
                continue;
            }
            if t.starts_with(b"  REF:") {
                let v = strip_quotes(t[6..].trim_ascii());
                if want(v.as_slice(), target) {
                    rows.push(Row {
                        unit: u.to_vec(),
                        kind,
                        id: id.clone(),
                        reference: v,
                    });
                }
                continue;
            }
            if kind == b"task" && t.starts_with(b"  REFS:") {
                let mut v = t[7..].trim_ascii();
                if v.first() == Some(&b'[') && v.last() == Some(&b']') && v.len() >= 2 {
                    v = &v[1..v.len() - 1];
                }
                for item in v
                    .split(|&c| c == b',')
                    .map(|x| x.trim_ascii())
                    .filter(|x| !x.is_empty())
                {
                    let w = strip_quotes(item);
                    if want(w.as_slice(), target) {
                        rows.push(Row {
                            unit: u.to_vec(),
                            kind,
                            id: id.clone(),
                            reference: w,
                        });
                    }
                }
            }
        }
    }
    rows
}

/// session.refs_to's decision: the reads' lacks, then a read plan.
pub fn decide_refs_to(job: &RefsTo, data: &Data) -> Decision {
    let all = match checked(job) {
        Ok(a) => a,
        Err(d) => return d,
    };
    match gathered(data, all) {
        Ok(_) => Decision::Planned(Plan::read()),
        Err(d) => d,
    }
}

/// session.refs_to's answer: the referrers and rows wire.
pub fn answer_refs_to(
    job: &RefsTo,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let all = checked(job).ok()?;
    let g = gathered(data, all).ok()?;
    let mut referrers: Vec<Bytes> = Vec::new();
    if !job.target.contains(&b'#') {
        for u in &g.units {
            let st = State::from_art(&u.state);
            if (all || st.active())
                && st
                    .ref_sessions
                    .as_ref()
                    .is_some_and(|rs| rs.iter().any(|r| r == &job.target))
            {
                referrers.push(u.unit.clone());
            }
        }
    }
    let mut rows: Vec<Row> = Vec::new();
    for (u, parts) in &g.arts {
        let arts: Vec<(Bytes, Art)> = parts
            .iter()
            .map(|(part, block, v)| (part.clone(), Art::value(true, v, *block)))
            .collect();
        rows.extend(refs_rows(u, &arts, &job.target));
    }
    let mut referrer_list = Vec::new();
    for (i, r) in referrers.iter().enumerate() {
        if i > 0 {
            referrer_list.push(b',');
        }
        referrer_list.extend_from_slice(&jstr(r));
    }
    let mut row_list = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        if i > 0 {
            row_list.push(b',');
        }
        row_list.extend_from_slice(&q_join(&[
            b"{\"unit\":",
            &jstr(&r.unit),
            b",\"kind\":",
            &jstr(r.kind),
            b",\"id\":",
            &jstr(&r.id),
            b",\"ref\":",
            &jstr(&r.reference),
            b"}",
        ]));
    }
    let wire = q_join(&[
        b"{\"unit\":",
        &jstr(&job.target),
        b",\"referrers\":[",
        &referrer_list,
        b"],\"rows\":[",
        &row_list,
        b"]}",
    ]);
    Some(Answer::RefsTo { wire })
}
