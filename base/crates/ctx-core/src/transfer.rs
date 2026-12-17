//! unit.transfer: the open tasks, findings, and journal entries one unit moves to another in one
//! batch, the two units' turn taken in name order and none on a dry run. The decision reads the
//! units, their selectors, and every other active unit's referrers, then plans one put for each
//! changed artifact; the answer is the record's data protocol bytes. Nothing here reads a file,
//! the clock, the environment, or a stream, and nothing starts a program.

use crate::contract::{
    ident_valid, Answer, Bytes, Code, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing,
    ListAnswer, Part, Plan, ReadCall, Refusal, RefusalKind, SelectorWord, Unit, Write,
    ERR_ENTITY_EXISTS, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION,
    ERR_STORAGE_CORRUPT, ERR_UNIT_CLOSED,
};
use crate::entry_text::{transfer_reason, transfer_what};
use crate::job::{SelectorList, Transfer};
use crate::model::{
    c_join, is_date, item_lines, item_text, Art, BlockKind, Closer, Item, Kind, State,
};
use crate::refs_to::{listing, one, refs_rows, Row};
use crate::tasks::{append_item, drop_item, gen_slug, need, unit_of};
use crate::text::{jstr, q_join};

/// One refusal of the transfer's own checks.
fn refuse(function: Function, code: Code, kind: RefusalKind) -> Decision {
    Decision::refused(Refusal::new(function, code, kind))
}

fn unit_not_found(function: Function, unit: &Unit) -> Decision {
    refuse(
        function,
        ERR_ENTITY_NOT_FOUND,
        RefusalKind::UnitNotFound {
            unit: unit.as_bytes().to_vec(),
        },
    )
}

/// The block a part's artifact parses as; the state, a lane recipe, and a lane report hold no
/// block.
fn block_of(part: &[u8]) -> Option<BlockKind> {
    match part {
        b"backlog" => Some(BlockKind::Backlog),
        b"knowledge" => Some(BlockKind::Knowledge),
        b"journal" => Some(BlockKind::Journal),
        p if p.starts_with(b"lane/") && p.ends_with(b"/journal") => Some(BlockKind::LaneJournal),
        _ => None,
    }
}

fn art_clone(arts: &[(Bytes, Art)], part: &[u8]) -> Art {
    arts.iter()
        .find(|(p, _)| p.as_slice() == part)
        .map_or_else(Art::absent, |(_, a)| a.clone())
}

fn put_art(arts: &mut Vec<(Bytes, Art)>, part: &[u8], art: Art) {
    if let Some(i) = arts.iter().position(|(p, _)| p.as_slice() == part) {
        arts[i].1 = art;
    } else {
        arts.push((part.to_vec(), art));
    }
}

/// The storage key of a logical part: a lane artifact lives under `lanes/`, as today's
/// stage_rel mapped it, and every other part under its own name.
fn storage_key(unit: &Unit, part: &[u8]) -> Bytes {
    match part.strip_prefix(b"lane/") {
        Some(rest) => q_join(&[unit.as_bytes(), b"/lanes/", rest]),
        None => q_join(&[unit.as_bytes(), b"/", part]),
    }
}

/// One unit's artifact: its part name, its block kind, and its stored bytes, kept unparsed while
/// deciding so a decision run from the top after each lack parses nothing of the referrers.
type RawPart<'a> = (Bytes, Option<BlockKind>, &'a [u8]);

/// A set of keys read in order, each a lone single-key group at its occurrence, as today's single
/// gets read them: each answered key's bytes or its absence; the rest from the first key not asked
/// named at once as one lack; or the first failed read refused, never read as absent.
fn read_set<'a>(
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

/// One unit's artifacts read as today's fetch_unit(all) did: the prefix listing, then one get per
/// key in the listing's order as one set, the state at the occurrence its earlier reads left it
/// at. The artifacts stay unparsed while deciding; the caller parses each once.
fn unit_parts<'a>(
    data: &'a Data,
    unit: &Unit,
    state_occurrence: usize,
    function: Function,
) -> Result<Vec<RawPart<'a>>, Decision> {
    let prefix = Key::unit_prefix(unit);
    let keys = match data.prefix(&prefix) {
        None => return Err(Decision::Lacked(Lacked::Prefix { prefix })),
        Some(ListAnswer::Failed(f)) => {
            return Err(Decision::refused(Refusal::unreadable(
                function,
                ReadCall::List,
                f.clone(),
            )))
        }
        Some(ListAnswer::Keys(keys)) => keys.clone(),
    };
    let uprefix = q_join(&[unit.as_bytes(), b"/"]);
    let mut found: Vec<(Bytes, Key, Option<BlockKind>, usize)> = Vec::new();
    let mut state_listed = false;
    for k in keys {
        let Some(rel) = k.strip_prefix(uprefix.as_slice()) else {
            continue;
        };
        if rel == b"state" {
            state_listed = true;
            found.push((
                b"state".to_vec(),
                Key::new(k.clone()),
                None,
                state_occurrence,
            ));
        } else if matches!(rel, b"backlog" | b"knowledge" | b"journal") {
            found.push((rel.to_vec(), Key::new(k.clone()), block_of(rel), 0));
        } else if let Some(rest) = rel.strip_prefix(b"lanes/") {
            let Some(slash) = rest.iter().position(|&c| c == b'/') else {
                continue;
            };
            let (lane, art) = (&rest[..slash], &rest[slash + 1..]);
            if !matches!(art, b"recipe" | b"journal" | b"report") || !ident_valid(lane) {
                continue;
            }
            let part = q_join(&[b"lane/", lane, b"/", art]);
            let block = block_of(&part);
            found.push((part, Key::new(k.clone()), block, 0));
        }
    }
    if !state_listed {
        return Err(unit_not_found(function, unit));
    }
    let ask_keys: Vec<(Key, usize)> = found
        .iter()
        .map(|(_, key, _, occurrence)| (key.clone(), *occurrence))
        .collect();
    let values = read_set(data, &ask_keys, function)?;
    let mut out = Vec::new();
    for ((part, _, block, _), v) in found.into_iter().zip(values) {
        if let Some(v) = v {
            out.push((part, block, v));
        }
    }
    Ok(out)
}

fn parsed(parts: &[RawPart<'_>]) -> Vec<(Bytes, Art)> {
    parts
        .iter()
        .map(|(part, block, v)| (part.clone(), Art::value(true, v, *block)))
        .collect()
}

fn part_art(parts: &[RawPart<'_>], part: &[u8]) -> Art {
    parts
        .iter()
        .find(|(p, _, _)| p.as_slice() == part)
        .map_or_else(Art::absent, |(_, block, v)| Art::value(true, v, *block))
}

/// The source or target unit's artifacts the decision's checks read: the state and the three
/// block artifacts. Lane artifacts stay raw until simulate runs, since no check reads them.
struct Needed {
    state: Art,
    backlog: Art,
    knowledge: Art,
    journal: Art,
}

fn needed(parts: &[RawPart<'_>]) -> Needed {
    Needed {
        state: part_art(parts, b"state"),
        backlog: part_art(parts, b"backlog"),
        knowledge: part_art(parts, b"knowledge"),
        journal: part_art(parts, b"journal"),
    }
}

/// All of one unit's artifacts parsed once: the decision's needed artifacts reused and each lane artifact
/// parsed here, when simulate runs.
fn build_arts(parts: &[RawPart<'_>], needed: &Needed) -> Vec<(Bytes, Art)> {
    parts
        .iter()
        .map(|(part, block, v)| {
            let art = match part.as_slice() {
                b"state" => needed.state.clone(),
                b"backlog" => needed.backlog.clone(),
                b"knowledge" => needed.knowledge.clone(),
                b"journal" => needed.journal.clone(),
                _ => Art::value(true, v, *block),
            };
            (part.clone(), art)
        })
        .collect()
}

/// Today's sel_list rule for a finding NAME: a first ASCII alphanumeric or underscore, then ASCII
/// alphanumerics, underscores, and dashes.
fn finding_selector_ok(s: &[u8]) -> bool {
    !s.is_empty()
        && (s[0].is_ascii_alphanumeric() || s[0] == b'_')
        && s.iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

/// One selector list as today's plist and sel_list read it: the count's digits, each element the
/// count names, then each value's shape, kept once in the order given.
fn selector_list(
    function: Function,
    key: &[u8],
    list: &SelectorList,
    what: SelectorWord,
    ok: fn(&[u8]) -> bool,
) -> Result<Vec<Bytes>, Decision> {
    let values = match list {
        SelectorList::Handed(v) => v.clone(),
        SelectorList::Listed(l) => {
            if l.count.is_empty() || !l.count.iter().all(u8::is_ascii_digit) {
                return Err(refuse(
                    function,
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::MalformedListCount { key: key.to_vec() },
                ));
            }
            let n: usize = String::from_utf8_lossy(&l.count).parse().unwrap_or(0);
            let mut v = Vec::new();
            for i in 1..=n {
                match l.items.get(i - 1) {
                    Some(x) => v.push(x.clone()),
                    None => {
                        return Err(refuse(
                            function,
                            ERR_INVALID_ARGUMENT,
                            RefusalKind::ListLacksElement {
                                key: key.to_vec(),
                                element: i,
                            },
                        ))
                    }
                }
            }
            v
        }
    };
    let mut out = Vec::new();
    for x in values {
        if !ok(&x) {
            return Err(refuse(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::MalformedSelector { what, value: x },
            ));
        }
        if !out.iter().any(|y| y == &x) {
            out.push(x);
        }
    }
    Ok(out)
}

/// The state's current anchor as today's want_anchor_named read it, naming the unit.
fn want_anchor(state: &Art, unit: &Unit, function: Function) -> Result<(), Decision> {
    let st = State::from_art(state);
    let ok = st.anchor.first() == Some(&b'A')
        && st.anchor.len() > 1
        && st.anchor[1..].iter().all(u8::is_ascii_digit)
        && st.has_anchor_line;
    if !ok {
        return Err(refuse(
            function,
            ERR_STORAGE_CORRUPT,
            RefusalKind::UnitAnchorMalformed {
                unit: unit.as_bytes().to_vec(),
                anchor: st.anchor,
            },
        ));
    }
    Ok(())
}

/// The fetched round: both units' parts raw with the checks' needed, the selected items, and the
/// outside referrers, each active unit's artifacts kept as bytes until the answer parses them.
struct World<'a> {
    src: Unit,
    tgt: Unit,
    src_parts: Vec<RawPart<'a>>,
    tgt_parts: Vec<RawPart<'a>>,
    src_needed: Needed,
    tgt_needed: Needed,
    tasks: Vec<usize>,
    findings: Vec<usize>,
    entries: Vec<usize>,
    task_slugs: Vec<Bytes>,
    finding_names: Vec<Bytes>,
    entry_slugs: Vec<Bytes>,
    outside: Vec<(Bytes, Vec<RawPart<'a>>)>,
}

/// The transfer's plan and answer data: the selected names, the pointer, the forward count, and
/// one put per changed artifact.
struct Moved {
    tasks: Vec<Bytes>,
    findings: Vec<Bytes>,
    entries: Vec<Bytes>,
    pointer: Bytes,
    forwarded: usize,
    writes: Vec<Write>,
}

/// The reads and checks one decision stands on, asked in today's order: the two states, both
/// units' artifacts, the selectors, the date and second, the collisions, then every unit's state
/// and every other active unit's artifacts for the outside referrers.
fn gather<'a>(job: &Transfer, data: &'a Data) -> Result<World<'a>, Decision> {
    let function = Function::Transfer;
    let src = unit_of(&job.source, function)?;
    let tgt = unit_of(&job.target, function)?;
    if src == tgt {
        return Err(refuse(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::TransferSameUnit {
                unit: src.as_bytes().to_vec(),
            },
        ));
    }
    if let Some(x) = job.extra.first() {
        return Err(refuse(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: x.clone(),
            },
        ));
    }
    let src_state = Key::unit_part(&src, &Part::state());
    if one(data, src_state, 0, None, function)?.is_none() {
        return Err(unit_not_found(function, &src));
    }
    let tgt_state = Key::unit_part(&tgt, &Part::state());
    if one(data, tgt_state, 0, None, function)?.is_none() {
        return Err(unit_not_found(function, &tgt));
    }
    let src_parts = unit_parts(data, &src, 1, function)?;
    let tgt_parts = unit_parts(data, &tgt, 1, function)?;
    let src_needed = needed(&src_parts);
    let tgt_needed = needed(&tgt_parts);
    for (unit, needed) in [(&src, &src_needed), (&tgt, &tgt_needed)] {
        if State::from_art(&needed.state).status == b"CLOSED" {
            return Err(refuse(
                function,
                ERR_UNIT_CLOSED,
                RefusalKind::UnitClosed {
                    unit: unit.as_bytes().to_vec(),
                },
            ));
        }
    }
    want_anchor(&src_needed.state, &src, function)?;
    want_anchor(&tgt_needed.state, &tgt, function)?;
    let tasks = selector_list(
        function,
        b"tasks",
        &job.tasks,
        SelectorWord::TaskSlug,
        ident_valid,
    )?;
    let findings = selector_list(
        function,
        b"findings",
        &job.findings,
        SelectorWord::FindingName,
        finding_selector_ok,
    )?;
    let entries = selector_list(
        function,
        b"entries",
        &job.entries,
        SelectorWord::EntrySlug,
        ident_valid,
    )?;
    let groups = selector_list(
        function,
        b"groups",
        &job.groups,
        SelectorWord::Group,
        ident_valid,
    )?;
    if tasks.is_empty() && findings.is_empty() && entries.is_empty() && groups.is_empty() {
        return Err(refuse(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::TransferNoSelector,
        ));
    }
    let date = need(function, b"date", job.date.as_ref())?;
    let epoch = need(function, b"epoch", job.epoch.as_ref())?;
    if !is_date(date) {
        return Err(refuse(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::DateMalformed,
        ));
    }
    if epoch.is_empty() || !epoch.iter().all(u8::is_ascii_digit) {
        return Err(refuse(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::EpochMalformed,
        ));
    }
    let src_backlog = &src_needed.backlog;
    let src_knowledge = &src_needed.knowledge;
    let src_journal = &src_needed.journal;
    let tgt_backlog = &tgt_needed.backlog;
    let tgt_knowledge = &tgt_needed.knowledge;
    let tgt_journal = &tgt_needed.journal;
    let mut ti = Vec::new();
    for t in &tasks {
        let i = match src_backlog.find_task(t) {
            Ok(i) => i,
            Err(_) => {
                return Err(refuse(
                    function,
                    ERR_ENTITY_NOT_FOUND,
                    RefusalKind::TaskNotFound {
                        slug: t.clone(),
                        unit: src.as_bytes().to_vec(),
                    },
                ))
            }
        };
        if src_backlog.items[i].status() == b"DONE" {
            return Err(refuse(
                function,
                ERR_INVALID_TRANSITION,
                RefusalKind::TransferDoneTask { slug: t.clone() },
            ));
        }
        ti.push(i);
    }
    ti.sort();
    let mut fi = Vec::new();
    for f in &findings {
        let i = match src_knowledge.find_finding(f) {
            Ok(i) => i,
            Err(_) => {
                return Err(refuse(
                    function,
                    ERR_ENTITY_NOT_FOUND,
                    RefusalKind::FindingNotFound {
                        name: f.clone(),
                        unit: src.as_bytes().to_vec(),
                    },
                ))
            }
        };
        let it = &src_knowledge.items[i];
        if it.sup_name.is_some() || src_knowledge.superseded_by.contains_key(f) {
            return Err(refuse(
                function,
                ERR_INVALID_TRANSITION,
                RefusalKind::TransferChain {
                    name: f.clone(),
                    unit: src.as_bytes().to_vec(),
                },
            ));
        }
        fi.push(i);
    }
    fi.sort();
    let mut sel_entries = Vec::new();
    for e in &entries {
        let i = match src_journal.last_occurrence(e) {
            Some(i) => i,
            None => {
                return Err(refuse(
                    function,
                    ERR_ENTITY_NOT_FOUND,
                    RefusalKind::EntryNotFound {
                        slug: e.clone(),
                        unit: src.as_bytes().to_vec(),
                    },
                ))
            }
        };
        let it = &src_journal.items[i];
        if it.closed_by != 0 {
            return Err(refuse(
                function,
                ERR_INVALID_TRANSITION,
                RefusalKind::TransferClosedEntry {
                    slug: e.clone(),
                    unit: src.as_bytes().to_vec(),
                },
            ));
        }
        if it.occurrence > 1 {
            return Err(refuse(
                function,
                ERR_INVALID_TRANSITION,
                RefusalKind::TransferLegacyDuplicate {
                    slug: e.clone(),
                    unit: src.as_bytes().to_vec(),
                },
            ));
        }
        sel_entries.push(i);
    }
    for g in &groups {
        let mut n = 0;
        for (i, it) in src_journal.items.iter().enumerate() {
            if it.kind() == Kind::Entry
                && it.group.as_ref().is_some_and(|x| x == g)
                && it.closed_by == 0
            {
                if it.occurrence > 1 {
                    return Err(refuse(
                        function,
                        ERR_INVALID_TRANSITION,
                        RefusalKind::TransferLegacyDuplicate {
                            slug: it.slug().to_vec(),
                            unit: src.as_bytes().to_vec(),
                        },
                    ));
                }
                sel_entries.push(i);
                n += 1;
            }
        }
        if n == 0 {
            return Err(refuse(
                function,
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::TransferEmptyGroup {
                    group: g.clone(),
                    unit: src.as_bytes().to_vec(),
                },
            ));
        }
    }
    sel_entries.sort();
    sel_entries.dedup();
    let mut esl = Vec::new();
    for i in &sel_entries {
        let s = src_journal.items[*i].slug().to_vec();
        if tgt_journal.held(&s).is_some() {
            return Err(refuse(
                function,
                ERR_ENTITY_EXISTS,
                RefusalKind::EntryExists {
                    slug: s.clone(),
                    unit: tgt.as_bytes().to_vec(),
                },
            ));
        }
        esl.push(s);
    }
    let mut tsl = Vec::new();
    for i in &ti {
        let s = src_backlog.items[*i].slug().to_vec();
        if tgt_backlog.find_task(&s).is_ok() {
            return Err(refuse(
                function,
                ERR_ENTITY_EXISTS,
                RefusalKind::TaskExists {
                    slug: s.clone(),
                    unit: tgt.as_bytes().to_vec(),
                },
            ));
        }
        tsl.push(s);
    }
    let mut fsl = Vec::new();
    for i in &fi {
        let s = src_knowledge.items[*i].name().to_vec();
        if tgt_knowledge.find_finding(&s).is_ok() {
            return Err(refuse(
                function,
                ERR_ENTITY_EXISTS,
                RefusalKind::FindingExists {
                    name: s.clone(),
                    unit: tgt.as_bytes().to_vec(),
                },
            ));
        }
        fsl.push(s);
    }
    let names = listing(data, function)?;
    let state_keys: Vec<(Key, usize)> = names
        .iter()
        .map(|u| {
            let occurrence = if u.as_slice() == src.as_bytes() || u.as_slice() == tgt.as_bytes() {
                2
            } else {
                0
            };
            (Key::new(q_join(&[u, b"/state"])), occurrence)
        })
        .collect();
    let state_values = read_set(data, &state_keys, function)?;
    let mut states = Vec::new();
    for (u, v) in names.iter().zip(state_values) {
        if let Some(st) = v {
            states.push((u.clone(), Art::value(true, st, None)));
        }
    }
    let mut outside = Vec::new();
    for (u, st) in &states {
        if u.as_slice() == src.as_bytes() || u.as_slice() == tgt.as_bytes() {
            continue;
        }
        if !State::from_art(st).active() {
            continue;
        }
        let Ok(unit) = Unit::new(u) else {
            continue;
        };
        let parts = unit_parts(data, &unit, 1, function)?;
        outside.push((u.clone(), parts));
    }
    Ok(World {
        src,
        tgt,
        src_parts,
        tgt_parts,
        src_needed,
        tgt_needed,
        tasks: ti,
        findings: fi,
        entries: sel_entries,
        task_slugs: tsl,
        finding_names: fsl,
        entry_slugs: esl,
        outside,
    })
}

/// The move simulated over the fetched artifacts: the copies, the pointer, the forwards, and the
/// changed keys' final bytes, without writing one.
fn simulate(w: World<'_>, job: &Transfer) -> Moved {
    let World {
        src,
        tgt,
        src_parts,
        tgt_parts,
        src_needed,
        tgt_needed,
        tasks,
        findings,
        entries,
        task_slugs,
        finding_names,
        entry_slugs,
        outside: _,
    } = w;
    let mut src_arts = build_arts(&src_parts, &src_needed);
    let mut tgt_arts = build_arts(&tgt_parts, &tgt_needed);
    let mut changed: Vec<(Unit, Bytes)> = Vec::new();
    let tanchor = State::from_art(&art_clone(&tgt_arts, b"state")).anchor;
    let src_state = art_clone(&src_arts, b"state");
    let src_journal_before = art_clone(&src_arts, b"journal");
    let mut tgt_journal = art_clone(&tgt_arts, b"journal");
    if !entry_slugs.is_empty() {
        for (j, i) in entries.iter().enumerate() {
            let it = &src_journal_before.items[*i];
            let mut copy = it.clone();
            copy.anchor = Some(tanchor.clone());
            copy.closers.clear();
            copy.refs.push(q_join(&[
                b"unit#",
                src.as_bytes(),
                b"/entry/",
                &entry_slugs[j],
            ]));
            let text = item_text(&copy, None);
            append_item(&mut tgt_journal, BlockKind::Journal, &text, false);
        }
        put_art(&mut tgt_arts, b"journal", tgt_journal);
        changed.push((tgt.clone(), b"journal".to_vec()));
    }
    let mut src_backlog = art_clone(&src_arts, b"backlog");
    let mut tgt_backlog = art_clone(&tgt_arts, b"backlog");
    if !task_slugs.is_empty() {
        for i in &tasks {
            let text = item_lines(&src_backlog.items[*i]);
            append_item(&mut tgt_backlog, BlockKind::Backlog, &text, false);
        }
        for s in &task_slugs {
            if let Ok(i) = src_backlog.find_task(s) {
                drop_item(&mut src_backlog, BlockKind::Backlog, i);
            }
        }
        put_art(&mut src_arts, b"backlog", src_backlog);
        put_art(&mut tgt_arts, b"backlog", tgt_backlog);
        changed.push((tgt.clone(), b"backlog".to_vec()));
        changed.push((src.clone(), b"backlog".to_vec()));
    }
    let mut src_knowledge = art_clone(&src_arts, b"knowledge");
    let mut tgt_knowledge = art_clone(&tgt_arts, b"knowledge");
    if !finding_names.is_empty() {
        for i in &findings {
            let text = item_lines(&src_knowledge.items[*i]);
            append_item(&mut tgt_knowledge, BlockKind::Knowledge, &text, false);
        }
        for s in &finding_names {
            if let Ok(i) = src_knowledge.find_finding(s) {
                drop_item(&mut src_knowledge, BlockKind::Knowledge, i);
            }
        }
        put_art(&mut src_arts, b"knowledge", src_knowledge);
        put_art(&mut tgt_arts, b"knowledge", tgt_knowledge);
        changed.push((tgt.clone(), b"knowledge".to_vec()));
        changed.push((src.clone(), b"knowledge".to_vec()));
    }
    let mut pairs: Vec<(Bytes, Bytes)> = Vec::new();
    for s in &task_slugs {
        pairs.push((
            q_join(&[b"unit#", src.as_bytes(), b"/task/", s]),
            q_join(&[b"unit#", tgt.as_bytes(), b"/task/", s]),
        ));
    }
    for s in &finding_names {
        pairs.push((
            q_join(&[b"unit#", src.as_bytes(), b"/finding/", s]),
            q_join(&[b"unit#", tgt.as_bytes(), b"/finding/", s]),
        ));
    }
    let mut forwarded = 0usize;
    for (part, art) in src_arts.iter_mut() {
        let n = fwd_art(art, part.as_slice(), &pairs);
        if n > 0 {
            forwarded += n;
            let bytes = art.bytes();
            *art = Art::value(true, &bytes, block_of(part.as_slice()));
            changed.push((src.clone(), part.clone()));
        }
    }
    for (part, art) in tgt_arts.iter_mut() {
        let n = fwd_art(art, part.as_slice(), &pairs);
        if n > 0 {
            forwarded += n;
            let bytes = art.bytes();
            *art = Art::value(true, &bytes, block_of(part.as_slice()));
            changed.push((tgt.clone(), part.clone()));
        }
    }
    let mut src_journal = art_clone(&src_arts, b"journal");
    let base = q_join(&[
        job.date.as_deref().unwrap_or_default(),
        b"-event-",
        job.epoch.as_deref().unwrap_or_default(),
    ]);
    let pointer = gen_slug(&src_journal, &base);
    let mut parts: Vec<Bytes> = Vec::new();
    if !task_slugs.is_empty() {
        parts.push(q_join(&[b"tasks ", &c_join(&task_slugs, b", ")]));
    }
    if !finding_names.is_empty() {
        parts.push(q_join(&[b"findings ", &c_join(&finding_names, b", ")]));
    }
    if !entry_slugs.is_empty() {
        parts.push(q_join(&[b"entries ", &c_join(&entry_slugs, b", ")]));
    }
    let what = transfer_what(tgt.as_bytes(), &parts);
    let mut pointer_refs = Vec::new();
    for s in &entry_slugs {
        pointer_refs.push(q_join(&[b"unit#", tgt.as_bytes(), b"/entry/", s]));
    }
    for s in &task_slugs {
        pointer_refs.push(q_join(&[b"unit#", tgt.as_bytes(), b"/task/", s]));
    }
    for s in &finding_names {
        pointer_refs.push(q_join(&[b"unit#", tgt.as_bytes(), b"/finding/", s]));
    }
    let mut closers = Vec::new();
    if !entry_slugs.is_empty() {
        closers.push(Closer {
            kind: b"CLOSES".to_vec(),
            targets: entry_slugs.clone(),
            verdict: Some(b"superseded".to_vec()),
            reason: Some(transfer_reason(tgt.as_bytes())),
            xt: None,
            line: 0,
        });
    }
    let item = Item {
        kind: Some(Kind::Entry),
        slug: Some(pointer.clone()),
        anchor: Some(State::from_art(&src_state).anchor),
        what: Some(what),
        thread: Some(b"none".to_vec()),
        refs: pointer_refs,
        closers,
        ..Default::default()
    };
    append_item(
        &mut src_journal,
        BlockKind::Journal,
        &item_text(&item, None),
        false,
    );
    put_art(&mut src_arts, b"journal", src_journal);
    changed.push((src.clone(), b"journal".to_vec()));
    let mut keys: Vec<(Unit, Bytes)> = Vec::new();
    for k in changed {
        if !keys.contains(&k) {
            keys.push(k);
        }
    }
    let mut writes = Vec::new();
    for (unit, part) in keys {
        let art = if unit == src {
            art_clone(&src_arts, &part)
        } else {
            art_clone(&tgt_arts, &part)
        };
        writes.push(Write::Put {
            key: Key::new(storage_key(&unit, &part)),
            value: art.bytes(),
        });
    }
    Moved {
        tasks: task_slugs,
        findings: finding_names,
        entries: entry_slugs,
        pointer,
        forwarded,
        writes,
    }
}

fn is_slug(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'-'
}

fn is_addr(c: u8) -> bool {
    is_slug(c) || c == b'.' || c == b'#' || c == b'/'
}

/// fwd_line: every exact moved address written as its target address; an occurrence counts when no
/// address character stands before it and no slug character after it, a trailing period cut only
/// when no slug character follows it.
fn fwd_line(s: &[u8], pairs: &[(Bytes, Bytes)]) -> (Bytes, usize) {
    let mut out = s.to_vec();
    let mut count = 0;
    for (old, new) in pairs {
        if old.is_empty() || !out.windows(old.len()).any(|w| w == old.as_slice()) {
            continue;
        }
        let mut o = Vec::with_capacity(out.len());
        let mut pos = 0;
        while let Some(p) = find_at(&out, old, pos) {
            let before = if p > 0 { out[p - 1] } else { 0 };
            let next = out.get(p + old.len()).copied();
            let after = out.get(p + old.len() + 1).copied();
            let mut hit = before == 0 || !is_addr(before);
            if hit {
                hit = match next {
                    None => true,
                    Some(b'.') => after.is_none_or(|c| !is_slug(c)),
                    Some(c) => !is_addr(c),
                };
            }
            o.extend_from_slice(&out[pos..p]);
            if hit {
                o.extend_from_slice(new);
                count += 1;
            } else {
                o.extend_from_slice(old);
            }
            pos = p + old.len();
        }
        o.extend_from_slice(&out[pos..]);
        out = o;
    }
    (out, count)
}

fn find_at(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    (from..=hay.len() - needle.len()).find(|&i| &hay[i..i + needle.len()] == needle)
}

/// One artifact's lines forwarded in place, the lines today's fwd_art skipped kept as they are.
fn fwd_art(art: &mut Art, part: &[u8], pairs: &[(Bytes, Bytes)]) -> usize {
    let is_state = part == b"state";
    let is_doc =
        part.starts_with(b"lane/") && (part.ends_with(b"/recipe") || part.ends_with(b"/report"));
    let mut n = 0;
    for line in &mut art.lines {
        let s = line.body.clone();
        if s.first() == Some(&b'@') || s.first() == Some(&b'#') {
            continue;
        }
        if is_state
            && (s.starts_with(b"ref_sessions")
                || s.starts_with(b"repos")
                || s.starts_with(b"status")
                || s.starts_with(b"current_anchor"))
        {
            continue;
        }
        if !is_state
            && !is_doc
            && (s.starts_with(b"  NOTE:")
                || s.starts_with(b"  CLOSES:")
                || s.starts_with(b"  SUPERSEDES:"))
        {
            continue;
        }
        let (t, c) = fwd_line(&s, pairs);
        if c > 0 {
            line.body = t;
            n += c;
        }
    }
    n
}

/// unit.transfer's decision: the reads' lacks and checks, then one plan of the changed artifacts
/// (empty on a dry run).
pub fn decide_transfer(job: &Transfer, data: &Data) -> Decision {
    match gather(job, data) {
        Ok(w) => {
            let m = simulate(w, job);
            Decision::Planned(if job.dry {
                Plan::read()
            } else {
                Plan::write(m.writes)
            })
        }
        Err(d) => d,
    }
}

/// unit.transfer's answer: today's plan, census, pointer, and outside rows wire.
pub fn answer_transfer(
    job: &Transfer,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let w = gather(job, data).ok()?;
    let mut moved_refs = Vec::new();
    for s in &w.task_slugs {
        moved_refs.push(q_join(&[b"unit#", w.src.as_bytes(), b"/task/", s]));
    }
    for s in &w.finding_names {
        moved_refs.push(q_join(&[b"unit#", w.src.as_bytes(), b"/finding/", s]));
    }
    let mut outside_rows: Vec<Row> = Vec::new();
    for (u, parts) in &w.outside {
        let arts = parsed(parts);
        for r in refs_rows(u, &arts, w.src.as_bytes()) {
            if moved_refs.iter().any(|m| m == &r.reference) {
                outside_rows.push(r);
            }
        }
    }
    let m = simulate(w, job);
    let mut outside = Vec::new();
    for (i, r) in outside_rows.iter().enumerate() {
        if i > 0 {
            outside.push(b',');
        }
        outside.extend_from_slice(&q_join(&[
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
        b"{\"source\":",
        &jstr(&job.source),
        b",\"target\":",
        &jstr(&job.target),
        b",\"dry_run\":",
        if job.dry { b"true" } else { b"false" },
        b",\"tasks\":[",
        &crate::model::jstr_list(&m.tasks),
        b"],\"findings\":[",
        &crate::model::jstr_list(&m.findings),
        b"],\"entries\":[",
        &crate::model::jstr_list(&m.entries),
        b"],\"pointer\":",
        &jstr(&m.pointer),
        b",\"forwarded\":",
        m.forwarded.to_string().as_bytes(),
        b",\"outside\":[",
        &outside,
        b"]}",
    ]);
    Some(Answer::Transferred { wire })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_forward_rewrites_a_lane_recipes_tasks_and_refs() {
        let mut art = Art::value(
            true,
            b"@recipe l1 for unit#xa/task/t1\n  TASKS: unit#xa/task/t1, unit#xa/task/t10\n\nREFS ::\n  unit#xa/task/t1 the first task\n  unit#xa/finding/F1\n",
            None,
        );
        let pairs = vec![
            (b"unit#xa/task/t1".to_vec(), b"unit#xb/task/t1".to_vec()),
            (
                b"unit#xa/finding/F1".to_vec(),
                b"unit#xb/finding/F1".to_vec(),
            ),
        ];
        let n = fwd_art(&mut art, b"lane/l1/recipe", &pairs);
        assert_eq!(n, 3);
        let text = String::from_utf8_lossy(&art.bytes()).to_string();
        assert!(text.contains("TASKS: unit#xb/task/t1, unit#xa/task/t10"));
        assert!(text.contains("unit#xb/finding/F1"));
        assert!(text.contains("@recipe l1 for unit#xa/task/t1"));
    }
}
