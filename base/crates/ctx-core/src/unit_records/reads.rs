//! Family three reads: `ctx unit get`, `history`, `refers`, `events`, `search`, and `check` over
//! the unit namespace's records. Pure decisions over the data handed in, with every printed byte
//! composed in `wire::reads_text`.

use crate::contract::{
    AddressOutcome, Answer, Data, Decision, Function, Lacked, Landing, Plan, Ref, Refusal,
    ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
};
use crate::job::RecordJob;
use crate::record_write::mechanical::is_mechanical;
use crate::record_write::plan::removed_answer;
use crate::store_rule::search::ExactMatcher;
use crate::store_text::{self, Decl, Field, Record, Shape, ERR_SCHEMA_VIOLATION};
use crate::text::{jbool, jstr};
use crate::unit_records::{
    canonical_ref_form, load_prefix, load_unit, need_decl, need_prefix, need_value, parse_brief,
    parse_plan, parse_report, parse_stamp, parsed, record_answer, record_name, refuse_text,
    scope_label, stored_finding_name, BriefLine, KeyedRecord, ScopeRec,
};
use crate::wire::load_text as lt;
use crate::wire::reads_text as rt;
use crate::wire::unit_text::{self, RefusalText};

const GET: Function = Function::RecordGet;
const HISTORY: Function = Function::RecordHistory;
const REFERS: Function = Function::RecordRefers;
const EVENTS: Function = Function::RecordEvents;
const SEARCH: Function = Function::RecordSearch;
const CHECK: Function = Function::RecordCheck;

const GET_ACT: &[u8] = rt::ACT_GET;
const HISTORY_ACT: &[u8] = rt::ACT_HISTORY;
const REFERS_ACT: &[u8] = rt::ACT_REFERS;
const EVENTS_ACT: &[u8] = rt::ACT_EVENTS;
const SEARCH_ACT: &[u8] = rt::ACT_SEARCH;
const CHECK_ACT: &[u8] = rt::ACT_CHECK;

fn refuse(function: Function, code: crate::contract::Code, t: RefusalText) -> Decision {
    refuse_text(function, code, t)
}

fn last_segment(key: &[u8]) -> Vec<u8> {
    key.rsplit(|&c| c == b'/').next().unwrap_or(key).to_vec()
}

fn first_line(v: &[u8]) -> Vec<u8> {
    v.split(|&c| c == b'\n').next().unwrap_or(v).to_vec()
}

fn one_line_join(v: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, line) in v.split(|&c| c == b'\n').enumerate() {
        if i > 0 {
            out.push(b' ');
        }
        out.extend_from_slice(line);
    }
    out
}

fn join_bytes(items: &[Vec<u8>], sep: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, it) in items.iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(sep);
        }
        out.extend_from_slice(it);
    }
    out
}

fn join_display(items: &[Vec<u8>]) -> Vec<u8> {
    if items.is_empty() {
        rt::none().to_vec()
    } else {
        join_bytes(items, b", ")
    }
}

fn record_address(key: &[u8]) -> Vec<u8> {
    let mut out = b"unit#".to_vec();
    out.extend_from_slice(key);
    out
}

fn format_minute(at: &[u8]) -> Vec<u8> {
    if at.len() >= 16 {
        let mut out = at[..16].to_vec();
        if out.get(10) == Some(&b'T') {
            out[10] = b' ';
        }
        return out;
    }
    at.to_vec()
}

fn mechanical(name: &[u8]) -> bool {
    is_mechanical(name)
}

// ---------------------------------------------------------------- addresses and targets

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TargetKind {
    Unit,
    Scope,
    Note,
    Wait,
    Finding,
    Entry,
    Lane,
    Journal,
    LaneBrief,
    LaneBriefSection,
    LaneReport,
    LaneReportSection,
    LaneJournalList,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Target {
    raw: Vec<u8>,
    address: Vec<u8>,
    unit: Vec<u8>,
    key: Vec<u8>,
    kind: TargetKind,
    lane: Option<Vec<u8>>,
    id: Vec<u8>,
    section: Option<Vec<u8>>,
}

/// The brief key an old recipe section address names, from the recipe parser's section names:
/// `GOAL` to `goal` and so on, case-insensitive; anything the brief does not hold (BOOT, JOURNAL,
/// an unknown shape) maps to nothing and the address refuses.
fn brief_section_key(raw: &[u8]) -> Option<&'static [u8]> {
    let upper: Vec<u8> = raw.iter().map(u8::to_ascii_uppercase).collect();
    let flat: Vec<u8> = upper
        .iter()
        .map(|&c| if c == b' ' || c == b'(' { b'_' } else { c })
        .collect();
    let head = flat.split(|&c| c == b'_').next().unwrap_or(&flat);
    match head {
        b"GOAL" | b"BRIEF" | b"OBJECTIVE" => Some(b"goal"),
        b"BRANCH" | b"WORKTREE" => Some(b"branch"),
        b"WRITES" | b"WRITE" => Some(b"writes"),
        b"TASKS" | b"TASK" => Some(b"task"),
        b"DECISIONS" | b"DECISION" => Some(b"decision"),
        b"REFS" | b"REF" => Some(b"ref"),
        b"SCOPE" => Some(b"scope"),
        b"FACTS" | b"FACT" => Some(b"fact"),
        b"SUBSTRATE" => Some(b"substrate"),
        b"BOUNDARY" => Some(b"boundary"),
        b"REPORT" => Some(b"report"),
        _ => None,
    }
}

/// The unit and raw finding segment of an address shaped `[unit#]<unit>/finding/<segment>`.
fn finding_raw_segment(raw: &[u8]) -> Option<(Vec<u8>, &[u8])> {
    let path = match raw.strip_prefix(b"unit#") {
        Some(rest) if !rest.is_empty() => rest,
        Some(_) => return None,
        None => {
            if raw.contains(&b'#') {
                return None;
            }
            raw
        }
    };
    let segs: Vec<&[u8]> = path.split(|&c| c == b'/').collect();
    match segs.as_slice() {
        [unit, b"finding", name] if !unit.is_empty() && !name.is_empty() => {
            Some(((*unit).to_vec(), *name))
        }
        _ => None,
    }
}

/// Resolve an address whose raw spelling holds a finding segment: the exact stored spelling wins
/// when that key exists, else the stored form the one rule turns it into, else the storage
/// renaming rule's spelling when that key exists. The last answers existing stored legacy spellings
/// while new spellings resolve to the stored form.
fn resolve_finding_target(
    data: &Data,
    raw: &[u8],
    function: Function,
) -> Result<Option<Target>, Decision> {
    let Some((unit, seg)) = finding_raw_segment(raw) else {
        return Ok(None);
    };
    let mut candidates: Vec<Vec<u8>> = Vec::new();
    let exact_ok = !seg.is_empty()
        && seg
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'));
    if exact_ok {
        candidates.push(seg.to_vec());
    }
    let stored = stored_finding_name(seg);
    if let Some(s) = &stored {
        if !candidates.contains(s) {
            candidates.push(s.clone());
        }
    }
    let normalized =
        crate::record_write::rename::normalize_name(&record_name(&[&unit, b"finding", seg]));
    if let Some(last) = normalized.rsplit(|&c| c == b'/').next() {
        let last = last.to_vec();
        if !last.is_empty() && !candidates.contains(&last) {
            candidates.push(last);
        }
    }
    for cand in candidates {
        let key = record_name(&[&unit, b"finding", &cand]);
        if read_raw_record(data, &key, function)?.is_some() {
            let address = record_address(&key);
            return Ok(Some(Target {
                raw: raw.to_vec(),
                address,
                unit,
                key,
                kind: TargetKind::Finding,
                lane: None,
                id: cand,
                section: None,
            }));
        }
    }
    let Some(stored) = stored else {
        return Ok(None);
    };
    let key = record_name(&[&unit, b"finding", &stored]);
    let address = record_address(&key);
    Ok(Some(Target {
        raw: raw.to_vec(),
        address,
        unit,
        key,
        kind: TargetKind::Finding,
        lane: None,
        id: stored,
        section: None,
    }))
}

fn parse_target(raw: &[u8]) -> Option<Target> {
    if raw.is_empty() {
        return None;
    }
    let prefixed = raw.strip_prefix(b"unit#");
    let body = match prefixed {
        Some(rest) => {
            if rest.is_empty() {
                return None;
            }
            rest
        }
        None => {
            if raw.contains(&b'#') {
                return None;
            }
            raw
        }
    };
    let mut segs: Vec<Vec<u8>> = body.split(|&c| c == b'/').map(<[u8]>::to_vec).collect();
    if (prefixed.is_none() && segs.len() < 2) || segs.iter().any(|s| s.is_empty()) {
        return None;
    }
    if segs.get(1).map(Vec::as_slice) == Some(b"task") {
        segs[1] = b"scope".to_vec();
    }
    // An old lane recipe path, with or without a section suffix, reads the lane's brief; a
    // section suffix keeps only that brief key's lines and refuses when the brief does not hold it.
    let mut brief_section: Option<Vec<u8>> = None;
    if segs.get(1).map(Vec::as_slice) == Some(b"lane") && segs.len() >= 4 && segs[3] == b"recipe" {
        if segs.len() > 5 {
            return None;
        }
        if segs.len() == 5 {
            let key = brief_section_key(&segs[4])?;
            brief_section = Some(key.to_vec());
            segs.truncate(4);
        }
        segs[3] = b"brief".to_vec();
    }
    // The opaque lane journal record an earlier build named with a made-up date
    // (`1970-01-01-opaque-<hash>`) still answers under that old address at its current name
    // `opaque-<hash>`.
    if segs.len() == 5
        && segs.get(1).map(Vec::as_slice) == Some(b"lane")
        && segs.get(3).map(Vec::as_slice) == Some(b"journal")
    {
        if let Some(rest) = segs[4].strip_prefix(b"1970-01-01-") {
            if rest.starts_with(b"opaque-") {
                segs[4] = rest.to_vec();
            }
        }
    }
    // A finding's segment is taken as given and resolved into its stored name.
    if segs.len() == 3 && segs.get(1).map(Vec::as_slice) == Some(b"finding") {
        if let Some(name) = segs.get_mut(2) {
            *name = stored_finding_name(name)?;
        }
    }
    // The one renaming rule applies to every asked name, lane journal slugs among them: an old
    // time-stamped name finds its renamed record while an admitted name stays byte-identical.
    let path = crate::record_write::rename::normalize_name(&record_name(
        &segs.iter().map(Vec::as_slice).collect::<Vec<_>>(),
    ));
    let segs: Vec<&[u8]> = path.split(|&c| c == b'/').collect();
    if segs.iter().any(|s| s.is_empty()) {
        return None;
    }
    let unit = segs.first().map(|s| (*s).to_vec())?;
    let mut kind = TargetKind::Unit;
    let mut key = path.clone();
    let mut lane = None;
    let mut id = unit.clone();
    let mut section = brief_section;
    match segs.as_slice() {
        [_u] => {}
        [_u, k, i] => {
            kind = match *k {
                b"scope" => TargetKind::Scope,
                b"note" => TargetKind::Note,
                b"wait" => TargetKind::Wait,
                b"finding" => TargetKind::Finding,
                b"entry" => TargetKind::Entry,
                b"lane" => {
                    lane = Some((*i).to_vec());
                    TargetKind::Lane
                }
                _ => return None,
            };
            id = (*i).to_vec();
        }
        [_u, l, name, sub] if *l == b"lane" => {
            lane = Some((*name).to_vec());
            key = record_name(&[&unit, b"lane", name]);
            id = (*name).to_vec();
            kind = match *sub {
                b"brief" if section.is_some() => TargetKind::LaneBriefSection,
                b"brief" => TargetKind::LaneBrief,
                b"report" => TargetKind::LaneReport,
                b"journal" => TargetKind::LaneJournalList,
                _ => return None,
            };
        }
        [_u, l, name, sub, extra] if *l == b"lane" => {
            lane = Some((*name).to_vec());
            id = (*extra).to_vec();
            match *sub {
                b"journal" => {
                    key = path.clone();
                    kind = TargetKind::Journal;
                }
                b"report" => {
                    key = record_name(&[&unit, b"lane", name]);
                    kind = TargetKind::LaneReportSection;
                    section = Some((*extra).to_vec());
                }
                _ => return None,
            }
        }
        _ => return None,
    }
    let address = record_address(&path);
    Some(Target {
        raw: raw.to_vec(),
        address,
        unit,
        key,
        kind,
        lane,
        id,
        section,
    })
}

/// The old document key an address names, when the address has the shape of one of the old
/// documents a cleanup still owes (`<unit>/state`, `<unit>/backlog`, `<unit>/knowledge`,
/// `<unit>/journal`, `<unit>/lanes/<lane>/<recipe|journal|report>`). A unit-prefixed or bare
/// path answers its canonical key; anything else names no old document.
fn old_document_address(raw: &[u8]) -> Option<Vec<u8>> {
    let body = match raw.strip_prefix(b"unit#") {
        Some(rest) => {
            if rest.is_empty() {
                return None;
            }
            rest
        }
        None => {
            if raw.contains(&b'#') {
                return None;
            }
            raw
        }
    };
    if body.split(|&c| c == b'/').any(<[u8]>::is_empty) {
        return None;
    }
    crate::unit_records::old_document_key(body).then(|| body.to_vec())
}

fn target_container(kind: TargetKind) -> &'static [u8] {
    match kind {
        TargetKind::Unit => b"unit",
        TargetKind::Scope => b"scope",
        TargetKind::Note => b"note",
        TargetKind::Wait => b"wait",
        TargetKind::Finding => b"finding",
        TargetKind::Entry => b"entry",
        TargetKind::Lane | TargetKind::LaneBrief | TargetKind::LaneBriefSection => b"lane",
        TargetKind::LaneReport | TargetKind::LaneReportSection => b"lane",
        TargetKind::LaneJournalList | TargetKind::Journal => b"journal",
    }
}

/// One fetched address and its parsed record, or its removed answer.
enum FetchedTarget {
    Present {
        target: Target,
        rec: Record,
        journal: Vec<(Vec<u8>, Record)>,
    },
    UnwrittenReport {
        target: Target,
    },
    Removed {
        target: Target,
        why: Vec<u8>,
        at: Vec<u8>,
    },
}

fn read_raw_record(
    data: &Data,
    key: &[u8],
    function: Function,
) -> Result<Option<Vec<u8>>, Decision> {
    need_value(data, key, function)
}

fn read_journal_entries(
    data: &Data,
    target: &Target,
    function: Function,
    act: &[u8],
) -> Result<Vec<(Vec<u8>, Record)>, Decision> {
    let Some(lane) = &target.lane else {
        return Ok(Vec::new());
    };
    let prefix = record_name(&[&target.unit, b"lane", lane, b"journal", b""]);
    let keys = need_prefix(data, &prefix, function, act)?;
    let rows = crate::unit_records::fetch_listed(data, &keys, function, act)?;
    let mut out = Vec::new();
    for (key, bytes) in rows {
        let rec = parsed(&bytes, function, act)?;
        out.push((key, rec));
    }
    Ok(out)
}

fn fetch_target(
    data: &Data,
    target: &Target,
    function: Function,
    act: &[u8],
) -> Result<Option<FetchedTarget>, Decision> {
    let Some(bytes) = read_raw_record(data, &target.key, function)? else {
        // A missing name answers removed and why from its fixed removal record.
        let removal_key = crate::record_write::plan::removal_read_key(&target.key);
        let removal = need_value(data, &removal_key, function)?;
        match removed_answer(function, &target.key, removal.as_deref()) {
            Ok(Some(a)) => {
                return Ok(Some(FetchedTarget::Removed {
                    target: target.clone(),
                    why: a.why,
                    at: a.at,
                }))
            }
            Ok(None) => return Ok(None),
            Err(r) => return Err(Decision::Refused(r)),
        }
    };
    let rec = parsed(&bytes, function, act)?;
    if target.kind == TargetKind::LaneReport && rec.field(b"report").is_none() {
        return Ok(Some(FetchedTarget::UnwrittenReport {
            target: target.clone(),
        }));
    }
    if target.kind == TargetKind::LaneBriefSection {
        let key = target.section.as_deref().unwrap_or(b"");
        if !record_brief(&rec).iter().any(|l| l.key == key) {
            return Ok(None);
        }
    }
    if target.kind == TargetKind::LaneReportSection {
        let want = target.section.as_deref().unwrap_or(b"");
        let sections = rec
            .field(b"report")
            .filter(|f| f.shape == Shape::Block)
            .and_then(|f| parse_report(&f.body).ok())
            .unwrap_or_default();
        let strict = sections.iter().any(|s| s.name == want);
        if !strict && old_head_span(&rec, want).is_none() {
            return Ok(None);
        }
    }
    if matches!(
        target.kind,
        TargetKind::LaneReportSection
            | TargetKind::LaneReport
            | TargetKind::LaneBrief
            | TargetKind::LaneBriefSection
            | TargetKind::LaneJournalList
            | TargetKind::Lane
    ) && rec.field(b"handed_from").is_none()
        && rec.field(b"brief").is_none()
        && rec.field(b"report").is_none()
    {
        return Ok(None);
    }
    let journal = if matches!(target.kind, TargetKind::Lane | TargetKind::LaneJournalList) {
        read_journal_entries(data, target, function, act)?
    } else {
        Vec::new()
    };
    Ok(Some(FetchedTarget::Present {
        target: target.clone(),
        rec,
        journal,
    }))
}

// ---------------------------------------------------------------- get rendering

fn brief_goal(lines: &[BriefLine]) -> Vec<u8> {
    lines
        .iter()
        .find(|l| l.key == b"goal")
        .map(|l| l.value.clone())
        .unwrap_or_default()
}

fn record_brief(rec: &Record) -> Vec<BriefLine> {
    rec.field(b"brief")
        .filter(|f| f.shape == Shape::Block)
        .and_then(|f| parse_brief(&f.body).ok())
        .unwrap_or_default()
}

fn record_summary(kind: TargetKind, rec: &Record) -> Vec<u8> {
    match kind {
        TargetKind::Unit | TargetKind::Scope => first_line(&rec.value(b"objective")),
        TargetKind::Note => first_line(&rec.value(b"text")),
        TargetKind::Wait => first_line(&rec.value(b"for")),
        TargetKind::Finding => first_line(&rec.value(b"statement")),
        TargetKind::Entry | TargetKind::Journal => first_line(&rec.value(b"what")),
        TargetKind::Lane | TargetKind::LaneBrief => {
            let goal = brief_goal(&record_brief(rec));
            if goal.is_empty() {
                first_line(&rec.value(b"handed_from"))
            } else {
                first_line(&goal)
            }
        }
        TargetKind::LaneBriefSection => brief_goal(&record_brief(rec)),
        TargetKind::LaneReport | TargetKind::LaneReportSection => {
            let sections = rec
                .field(b"report")
                .filter(|f| f.shape == Shape::Block)
                .and_then(|f| parse_report(&f.body).ok())
                .unwrap_or_default();
            sections
                .first()
                .map(|s| first_line(&s.text))
                .unwrap_or_default()
        }
        TargetKind::LaneJournalList => b"".to_vec(),
    }
}

fn display_field_value(rec: &Record, f: &Field) -> Vec<u8> {
    match f.shape {
        Shape::Block => one_line_join(&f.body),
        Shape::Line => match f.name.as_slice() {
            b"about" => join_display(&crate::unit_records::display_scopes(&f.values)),
            b"settled_in" => {
                if f.values.first().is_none_or(|v| v.is_empty()) {
                    rt::no_scope().to_vec()
                } else {
                    scope_label(f.values.first().map(Vec::as_slice).unwrap_or_default())
                }
            }
            b"digests" => join_display(&crate::unit_records::display_scopes(&f.values)),
            b"status" => {
                let v = f.values.first().cloned().unwrap_or_default();
                if v == b"withdrawn" {
                    let why = rec.value(b"withdrawn_why");
                    if why.is_empty() {
                        v
                    } else {
                        let mut out = v;
                        out.extend_from_slice(b": ");
                        out.extend_from_slice(unit_text::said_plain(&why));
                        out
                    }
                } else if v == b"replaced" {
                    let succ = rec.value(b"successor");
                    if succ.is_empty() {
                        v
                    } else {
                        let mut out = v;
                        out.extend_from_slice(b": ");
                        out.extend_from_slice(&succ);
                        out
                    }
                } else {
                    v
                }
            }
            _ => {
                if f.values.len() > 1 {
                    join_bytes(&f.values, b", ")
                } else {
                    let v = f.values.first().cloned().unwrap_or_default();
                    if said_field(&f.name) {
                        unit_text::said_plain(&v).to_vec()
                    } else {
                        v
                    }
                }
            }
        },
    }
}

/// Whether a field holds the display form of a stored `changed/wrong/not_said` fact.
fn said_field(name: &[u8]) -> bool {
    matches!(
        name,
        b"reason" | b"why" | b"left_why" | b"dropped_why" | b"withdrawn_why" | b"outcome" | b"met"
    )
}

fn push_field_for(out: &mut Vec<u8>, rec: &Record, f: &Field) {
    let label = rt::field_label_owned(&f.name);
    match f.shape {
        Shape::Block => {
            rt::push_block_head(out, &label);
            if !f.body.is_empty() {
                for line in f.body.split(|&c| c == b'\n') {
                    rt::push_block_line(out, line);
                }
            }
        }
        Shape::Line => {
            let v = display_field_value(rec, f);
            rt::push_field(out, &label, &v);
        }
    }
}

fn finding_status_display(rec: &Record) -> Vec<u8> {
    let v = rec.value(b"status");
    if v == b"withdrawn" {
        let why = rec.value(b"withdrawn_why");
        if !why.is_empty() {
            let mut out = v;
            out.extend_from_slice(b": ");
            out.extend_from_slice(unit_text::said_plain(&why));
            return out;
        }
    } else if v == b"replaced" {
        let succ = rec.value(b"successor");
        if !succ.is_empty() {
            let mut out = v;
            out.extend_from_slice(b": ");
            out.extend_from_slice(&succ);
            return out;
        }
    }
    v
}

fn render_finding(out: &mut Vec<u8>, rec: &Record) {
    rt::push_field(out, b"status", &finding_status_display(rec));
    let reason = rec.value(b"reason");
    if !reason.is_empty() {
        rt::push_field(out, b"why", unit_text::said_plain(&reason));
    }
    let said_by = rec.value(b"said_by");
    if !said_by.is_empty() {
        rt::push_field(out, rt::LBL_SAID_BY, &said_by);
    }
    let ruled_out = rec.value(b"ruled_out");
    if !ruled_out.is_empty() {
        rt::push_field(out, rt::LBL_RULED_OUT, &ruled_out);
    }
    let settled = rec.value(b"settled_in");
    let settled_display = if settled.is_empty() {
        rt::no_scope().to_vec()
    } else {
        scope_label(&settled)
    };
    rt::push_field(out, rt::LBL_SETTLED_IN, &settled_display);
    let digests = rec.values(b"digests");
    if !digests.is_empty() {
        rt::push_field(
            out,
            b"digests",
            &join_display(&crate::unit_records::display_scopes(&digests)),
        );
    }
    let refs = rec.values(b"ref");
    if !refs.is_empty() {
        rt::push_field(out, b"refs", &join_bytes(&refs, b", "));
    }
    let details = rec.value(b"details");
    if !details.is_empty() {
        rt::push_block_head(out, b"details");
        for line in details.split(|&c| c == b'\n') {
            rt::push_block_line(out, line);
        }
    }
}

fn render_record_body(out: &mut Vec<u8>, kind: TargetKind, rec: &Record) {
    if kind == TargetKind::Finding {
        render_finding(out, rec);
        return;
    }
    if matches!(kind, TargetKind::Entry | TargetKind::Journal) {
        if let Some(f) = rec.field(b"what") {
            let text = if f.shape == Shape::Block {
                f.body.clone()
            } else {
                f.values.first().cloned().unwrap_or_default()
            };
            if text.contains(&b'\n') {
                for line in text.split(|&c| c == b'\n').skip(1) {
                    rt::push_indented(out, line);
                }
            }
        }
    }
    let primary: &[u8] = match kind {
        TargetKind::Unit | TargetKind::Scope => b"objective",
        TargetKind::Note => b"text",
        TargetKind::Wait => b"for",
        TargetKind::Entry | TargetKind::Journal => b"what",
        TargetKind::Lane | TargetKind::LaneBrief => b"",
        _ => b"",
    };
    let mut refs: Vec<Vec<u8>> = Vec::new();
    for f in &rec.fields {
        if mechanical(&f.name) {
            continue;
        }
        if kind == TargetKind::Unit && f.name == b"outcome" && rec.value(b"status") == b"active" {
            continue;
        }
        if f.name == b"ref" {
            refs.extend(f.values.clone());
            continue;
        }
        if !primary.is_empty() && f.name == primary {
            continue;
        }
        if kind == TargetKind::Lane
            && matches!(f.name.as_slice(), b"brief" | b"report" | b"handed_from")
        {
            if f.name == b"brief" {
                let lines = record_brief(rec);
                rt::push_block_head(out, b"brief");
                for l in &lines {
                    let mut line = l.key.clone();
                    line.extend_from_slice(b": ");
                    line.extend_from_slice(&l.value);
                    rt::push_block_line(out, &line);
                }
            } else if f.name == b"report" {
                let sections = rec
                    .field(b"report")
                    .filter(|rf| rf.shape == Shape::Block)
                    .and_then(|rf| parse_report(&rf.body).ok())
                    .unwrap_or_default();
                rt::push_block_head(out, b"report");
                for s in &sections {
                    rt::push_block_line(out, &s.name);
                    for line in s.text.split(|&c| c == b'\n') {
                        let mut body = b"  ".to_vec();
                        body.extend_from_slice(line);
                        rt::push_block_line(out, &body);
                    }
                }
            } else {
                let h = rec.value(b"handed_from");
                rt::push_field(out, rt::LBL_HANDED_FROM, &h);
            }
            continue;
        }
        push_field_for(out, rec, f);
    }
    if !refs.is_empty() {
        rt::push_field(out, b"refs", &join_bytes(&refs, b", "));
    }
}

/// Whether one line of migrated report text is an old column-0 `@<NAME>` or `@claim <NAME>` head
/// for `want`, returning `Some(true)` for a strict `NAME ::` head and `Some(false)` for an old
/// `@` head, the rule `ctx unit get` read sections by before migration.
fn old_head_rule(line: &[u8], want: &[u8]) -> Option<bool> {
    let mut t = line;
    while let Some((&c, rest)) = t.split_last() {
        if c != b' ' && c != b'\t' && c != b'\r' {
            break;
        }
        t = rest;
    }
    if t.len() == want.len().saturating_add(1)
        && t.first() == Some(&b'@')
        && t.get(1..) == Some(want)
    {
        return Some(false);
    }
    if crate::lanes::section_head(t) == Some(want) {
        return Some(true);
    }
    if line.starts_with(b"@claim") && line.get(6).is_some_and(|&c| c == b' ' || c == b'\t') {
        let mut words = line
            .split(|&c| c == b' ' || c == b'\t')
            .filter(|w| !w.is_empty());
        let _ = words.next();
        if words.next() == Some(want) {
            return Some(false);
        }
    }
    None
}

/// The old span of one `@<NAME>` or `@claim <NAME>` head inside one migrated report text: from
/// its last matching head line to the line before the next column-0 `@`-alphabetic line, or for a
/// strict `NAME ::` head to the next non-blank column-0 line. The head line is part of the span.
fn old_head_span_in(text: &[u8], want: &[u8]) -> Option<Vec<u8>> {
    let lines: Vec<&[u8]> = text.split(|&c| c == b'\n').collect();
    let n = lines.len();
    let mut found: Option<(usize, bool)> = None;
    for (i, line) in lines.iter().enumerate() {
        if let Some(keyed) = old_head_rule(line, want) {
            found = Some((i, keyed));
        }
    }
    let (start, keyed) = found?;
    let mut end = start.saturating_add(1);
    if keyed {
        while end < n {
            let line = lines[end];
            let column_zero = matches!(
                line.first(),
                Some(&c) if c != b' ' && c != b'\t' && c != b'\r'
            );
            if column_zero {
                break;
            }
            end += 1;
        }
    } else {
        while end < n {
            let line = lines[end];
            if line.first() == Some(&b'@') && line.get(1).is_some_and(u8::is_ascii_alphabetic) {
                break;
            }
            end += 1;
        }
    }
    Some(lines.get(start..end).unwrap_or(&[]).join(&b'\n'))
}

/// Resolve an old `@<NAME>` or `@claim <NAME>` report section from the migrated report text when
/// no stored strict `NAME ::` section carries that name.
fn old_head_span(rec: &Record, want: &[u8]) -> Option<Vec<u8>> {
    let sections = rec
        .field(b"report")
        .filter(|f| f.shape == Shape::Block)
        .and_then(|f| parse_report(&f.body).ok())?;
    let mut found = None;
    for s in &sections {
        if let Some(span) = old_head_span_in(&s.text, want) {
            found = Some(span);
        }
    }
    found
}

fn push_report_sections(out: &mut Vec<u8>, rec: &Record, section: Option<&[u8]>) {
    let sections = rec
        .field(b"report")
        .filter(|f| f.shape == Shape::Block)
        .and_then(|f| parse_report(&f.body).ok())
        .unwrap_or_default();
    let mut strict_found = false;
    for s in &sections {
        if let Some(want) = section {
            if s.name != want {
                continue;
            }
            strict_found = true;
        }
        rt::push_block_head(out, &s.name);
        for line in s.text.split(|&c| c == b'\n') {
            rt::push_block_line(out, line);
        }
    }
    if let Some(want) = section {
        if !strict_found {
            if let Some(span) = old_head_span(rec, want) {
                rt::push_block_head(out, want);
                for line in span.split(|&c| c == b'\n') {
                    rt::push_block_line(out, line);
                }
            }
        }
    }
}

fn report_summary(rec: &Record, section: Option<&[u8]>) -> Vec<u8> {
    let sections = rec
        .field(b"report")
        .filter(|f| f.shape == Shape::Block)
        .and_then(|f| parse_report(&f.body).ok())
        .unwrap_or_default();
    for s in &sections {
        if section.is_none_or(|w| s.name == w) {
            return first_line(&s.text);
        }
    }
    if let Some(want) = section {
        if let Some(span) = old_head_span(rec, want) {
            return first_line(&span);
        }
    }
    Vec::new()
}

fn render_present(out: &mut Vec<u8>, item: &FetchedTarget) {
    let FetchedTarget::Present {
        target,
        rec,
        journal,
        ..
    } = item
    else {
        return;
    };
    match target.kind {
        TargetKind::LaneReport | TargetKind::LaneReportSection => {
            let section = target.section.as_deref();
            let summary = report_summary(rec, section);
            out.extend_from_slice(&rt::get_header(&target.address, &summary));
            push_report_sections(out, rec, section);
        }
        TargetKind::LaneJournalList => {
            if journal.is_empty() {
                out.extend_from_slice(&rt::lane_journal_empty(&target.address));
                out.push(b'\n');
            } else {
                for (key, entry) in journal {
                    let addr = record_address(key);
                    out.extend_from_slice(&rt::get_header(
                        &addr,
                        &first_line(&entry.value(b"what")),
                    ));
                    render_record_body(out, TargetKind::Journal, entry);
                }
            }
        }
        TargetKind::LaneBrief => {
            let lines = record_brief(rec);
            let goal = brief_goal(&lines);
            out.extend_from_slice(&rt::get_header(&target.address, &goal));
            for l in &lines {
                let mut line = l.key.clone();
                line.extend_from_slice(b": ");
                line.extend_from_slice(&l.value);
                rt::push_indented(out, &line);
            }
        }
        TargetKind::LaneBriefSection => {
            let lines = record_brief(rec);
            let key = target.section.as_deref().unwrap_or(b"");
            let chosen: Vec<&BriefLine> = lines.iter().filter(|l| l.key == key).collect();
            let summary = chosen
                .first()
                .map(|l| first_line(&l.value))
                .unwrap_or_default();
            out.extend_from_slice(&rt::get_header(&target.address, &summary));
            for l in chosen {
                let mut line = l.key.clone();
                line.extend_from_slice(b": ");
                line.extend_from_slice(&l.value);
                rt::push_indented(out, &line);
            }
        }
        _ => {
            let summary = record_summary(target.kind, rec);
            out.extend_from_slice(&rt::get_header(&target.address, &summary));
            render_record_body(out, target.kind, rec);
            if target.kind == TargetKind::Lane {
                for (key, entry) in journal {
                    let addr = record_address(key);
                    let what = first_line(&entry.value(b"what"));
                    out.extend_from_slice(&rt::get_header(&addr, &what));
                    render_record_body(out, TargetKind::Journal, entry);
                }
            }
        }
    }
}

fn json_field_value(f: &Field) -> Vec<u8> {
    match f.shape {
        Shape::Block => match f.name.as_slice() {
            b"plan" => {
                let lines = parse_plan(&f.body).unwrap_or_default();
                let mut out = vec![b'['];
                for (i, l) in lines.iter().enumerate() {
                    if i > 0 {
                        out.push(b',');
                    }
                    out.extend_from_slice(b"{\"text\":");
                    out.extend_from_slice(&jstr(&l.text));
                    out.extend_from_slice(b",\"ticked\":");
                    out.extend_from_slice(jbool(l.ticked));
                    out.push(b'}');
                }
                out.push(b']');
                out
            }
            b"rhythm_stamp" => match parse_stamp(&f.body) {
                Ok(s) => {
                    let mut out = b"{\"name\":".to_vec();
                    out.extend_from_slice(&jstr(&s.name));
                    out.extend_from_slice(b",\"step\":");
                    out.extend_from_slice(s.step.to_string().as_bytes());
                    out.extend_from_slice(b",\"gate\":");
                    out.extend_from_slice(&jstr(&s.gate));
                    out.push(b'}');
                    out
                }
                Err(_) => jstr(&f.body),
            },
            b"brief" => {
                let lines = parse_brief(&f.body).unwrap_or_default();
                let mut seen: Vec<Vec<u8>> = Vec::new();
                for l in &lines {
                    if !seen.contains(&l.key) {
                        seen.push(l.key.clone());
                    }
                }
                let mut out = vec![b'{'];
                for (i, key) in seen.iter().enumerate() {
                    if i > 0 {
                        out.push(b',');
                    }
                    out.extend_from_slice(&jstr(key));
                    out.push(b':');
                    let vals: Vec<Vec<u8>> = lines
                        .iter()
                        .filter(|l| &l.key == key)
                        .map(|l| jstr(&l.value))
                        .collect();
                    if vals.len() > 1 {
                        out.push(b'[');
                        out.extend_from_slice(&vals.join(&b','));
                        out.push(b']');
                    } else {
                        out.extend_from_slice(vals.first().map(Vec::as_slice).unwrap_or(b"\"\""));
                    }
                }
                out.push(b'}');
                out
            }
            b"report" => {
                let sections = parse_report(&f.body).unwrap_or_default();
                let mut out = vec![b'{'];
                for (i, s) in sections.iter().enumerate() {
                    if i > 0 {
                        out.push(b',');
                    }
                    out.extend_from_slice(&jstr(&s.name));
                    out.push(b':');
                    out.extend_from_slice(&jstr(&s.text));
                }
                out.push(b'}');
                out
            }
            _ => jstr(&f.body),
        },
        Shape::Line => {
            let list = matches!(
                f.name.as_slice(),
                b"ref"
                    | b"about"
                    | b"repos"
                    | b"ref_units"
                    | b"digests"
                    | b"closes"
                    | b"supersedes"
            ) || f.values.len() > 1;
            if list {
                let mut out = vec![b'['];
                for (i, v) in f.values.iter().enumerate() {
                    if i > 0 {
                        out.push(b',');
                    }
                    out.extend_from_slice(&jstr(v));
                }
                out.push(b']');
                out
            } else {
                let v = f.values.first().cloned().unwrap_or_default();
                if said_field(&f.name) {
                    jstr(unit_text::said_plain(&v))
                } else {
                    jstr(&v)
                }
            }
        }
    }
}

fn json_record(target: &Target, rec: &Record) -> Vec<u8> {
    let mut out = b"{\"address\":".to_vec();
    out.extend_from_slice(&jstr(&target.address));
    out.extend_from_slice(b",\"container\":");
    out.extend_from_slice(&jstr(target_container(target.kind)));
    out.extend_from_slice(b",\"name\":");
    out.extend_from_slice(&jstr(&target.id));
    for f in &rec.fields {
        if mechanical(&f.name) {
            continue;
        }
        if target.kind == TargetKind::Unit
            && f.name == b"outcome"
            && rec.value(b"status") == b"active"
        {
            continue;
        }
        out.push(b',');
        out.extend_from_slice(&jstr(&f.name));
        out.push(b':');
        out.extend_from_slice(&json_field_value(f));
    }
    crate::unit_records::load::push_mechanical_json(&mut out, rec);
    out.push(b'}');
    out
}

fn json_lane_journal(target: &Target, journal: &[(Vec<u8>, Record)]) -> Vec<u8> {
    let mut out = b"{\"address\":".to_vec();
    out.extend_from_slice(&jstr(&target.address));
    out.extend_from_slice(b",\"container\":\"journal\",\"name\":");
    out.extend_from_slice(&jstr(&target.id));
    out.extend_from_slice(b",\"entries\":[");
    for (i, (key, rec)) in journal.iter().enumerate() {
        if i > 0 {
            out.push(b',');
        }
        out.extend_from_slice(&json_journal_entry(key, rec));
    }
    out.extend_from_slice(b"]}");
    out
}

fn json_journal_entry(key: &[u8], rec: &Record) -> Vec<u8> {
    let mut out = b"{\"address\":".to_vec();
    out.extend_from_slice(&jstr(&record_address(key)));
    out.extend_from_slice(b",\"container\":\"journal\",\"name\":");
    out.extend_from_slice(&jstr(&last_segment(key)));
    for f in &rec.fields {
        if mechanical(&f.name) {
            continue;
        }
        out.push(b',');
        out.extend_from_slice(&jstr(&f.name));
        out.push(b':');
        out.extend_from_slice(&json_field_value(f));
    }
    crate::unit_records::load::push_mechanical_json(&mut out, rec);
    out.push(b'}');
    out
}

fn report_section_text(rec: &Record, want: &[u8]) -> Option<Vec<u8>> {
    let sections = rec
        .field(b"report")
        .filter(|f| f.shape == Shape::Block)
        .and_then(|f| parse_report(&f.body).ok())
        .unwrap_or_default();
    if let Some(s) = sections.iter().find(|s| s.name == want) {
        return Some(s.text.clone());
    }
    old_head_span(rec, want)
}

fn json_report_section(target: &Target, rec: &Record) -> Vec<u8> {
    let want = target.section.as_deref().unwrap_or(b"");
    let text = report_section_text(rec, want).unwrap_or_default();
    let mut out = b"{\"address\":".to_vec();
    out.extend_from_slice(&jstr(&target.address));
    out.extend_from_slice(b",\"container\":");
    out.extend_from_slice(&jstr(target_container(target.kind)));
    out.extend_from_slice(b",\"name\":");
    out.extend_from_slice(&jstr(&target.id));
    out.extend_from_slice(b",\"text\":");
    out.extend_from_slice(&jstr(&text));
    out.push(b'}');
    out
}

fn json_present(target: &Target, rec: &Record, journal: &[(Vec<u8>, Record)]) -> Vec<u8> {
    match target.kind {
        TargetKind::LaneJournalList => json_lane_journal(target, journal),
        TargetKind::LaneReportSection => json_report_section(target, rec),
        _ => json_record(target, rec),
    }
}

/// The canonical report address of one lane, `unit#<unit>/lane/<lane>/report`.
fn lane_report_address(unit: &[u8], lane: &[u8]) -> Vec<u8> {
    let mut out = b"unit#".to_vec();
    out.extend_from_slice(&record_name(&[unit, b"lane", lane, b"report"]));
    out
}

fn refuse_unwritten_report(function: Function, act: &[u8], target: &Target) -> Decision {
    let lane = target.lane.clone().unwrap_or_default();
    let address = lane_report_address(&target.unit, &lane);
    refuse(
        function,
        ERR_ENTITY_NOT_FOUND,
        rt::lane_report_not_written(act, &address, &target.unit, &lane),
    )
}

fn json_removed(target: &Target, why: &[u8], at: &[u8]) -> Vec<u8> {
    let mut out = b"{\"address\":".to_vec();
    out.extend_from_slice(&jstr(&target.address));
    out.extend_from_slice(b",\"container\":");
    out.extend_from_slice(&jstr(target_container(target.kind)));
    out.extend_from_slice(b",\"name\":");
    out.extend_from_slice(&jstr(&target.id));
    out.extend_from_slice(b",\"status\":\"removed\",\"why\":");
    out.extend_from_slice(&jstr(why));
    out.extend_from_slice(b",\"at\":");
    out.extend_from_slice(&jstr(at));
    out.push(b'}');
    out
}

struct GetBuilt {
    items: Vec<FetchedTarget>,
}

fn build_get(job: &RecordJob, data: &Data) -> Result<GetBuilt, Decision> {
    if job.operands.is_empty() {
        return Err(refuse(
            GET,
            ERR_INVALID_ARGUMENT,
            rt::get_names_nothing(b""),
        ));
    }
    let mut items = Vec::new();
    for raw in &job.operands {
        let target = match resolve_finding_target(data, raw, GET)? {
            Some(t) => Some(t),
            None => parse_target(raw),
        };
        let Some(target) = target else {
            if let Some(key) = old_document_address(raw) {
                if need_value(data, &key, GET)?.is_some() {
                    return Err(refuse(
                        GET,
                        ERR_SCHEMA_VIOLATION,
                        rt::old_document_stands(GET_ACT, &key),
                    ));
                }
            }
            return Err(refuse(
                GET,
                ERR_ENTITY_NOT_FOUND,
                rt::get_names_nothing(raw),
            ));
        };
        match fetch_target(data, &target, GET, GET_ACT)? {
            Some(FetchedTarget::UnwrittenReport { target }) => {
                return Err(refuse_unwritten_report(GET, GET_ACT, &target))
            }
            Some(item) => items.push(item),
            None => {
                return Err(refuse(
                    GET,
                    ERR_ENTITY_NOT_FOUND,
                    rt::get_names_nothing(raw),
                ))
            }
        }
    }
    Ok(GetBuilt { items })
}

/// Decide `ctx unit get`: fetch every named address, refusing the first that names nothing.
///
/// # Errors
///
/// Returns the refusal or the group, prefix, or address lack the loop must answer first.
pub fn decide_get(job: &RecordJob, data: &Data) -> Decision {
    match build_get(job, data) {
        Ok(_) => Decision::Planned(Plan::read()),
        Err(d) => d,
    }
}

/// Answer `ctx unit get` after its read decision.
pub fn answer_get(job: &RecordJob, data: &Data, _plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let built = build_get(job, data).ok()?;
    let mut out = Vec::new();
    if job.json {
        if built.items.len() == 1 {
            match built.items.first()? {
                FetchedTarget::Present {
                    target,
                    rec,
                    journal,
                } => out.extend_from_slice(&json_present(target, rec, journal)),
                FetchedTarget::UnwrittenReport { .. } => return None,
                FetchedTarget::Removed { target, why, at } => {
                    out.extend_from_slice(&json_removed(target, why, at))
                }
            }
            out.push(b'\n');
        } else {
            out.push(b'[');
            for (i, item) in built.items.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                match item {
                    FetchedTarget::Present {
                        target,
                        rec,
                        journal,
                    } => out.extend_from_slice(&json_present(target, rec, journal)),
                    FetchedTarget::UnwrittenReport { .. } => return None,
                    FetchedTarget::Removed { target, why, at } => {
                        out.extend_from_slice(&json_removed(target, why, at))
                    }
                }
            }
            out.extend_from_slice(b"]\n");
        }
    } else {
        for item in &built.items {
            match item {
                FetchedTarget::Present { .. } => render_present(&mut out, item),
                FetchedTarget::UnwrittenReport { .. } => {}
                FetchedTarget::Removed { target, why, at } => {
                    out.extend_from_slice(&rt::get_removed_text(&target.address, why, at))
                }
            }
        }
    }
    Some(record_answer(GET, out, Vec::new()))
}

// ---------------------------------------------------------------- history

struct TraceView {
    version: u64,
    at: Vec<u8>,
    change: Vec<u8>,
    why: Vec<u8>,
    part: Vec<u8>,
    whole: Vec<u8>,
}

fn list_traces(
    data: &Data,
    key: &[u8],
    function: Function,
    act: &[u8],
) -> Result<Vec<TraceView>, Decision> {
    let mut prefix = b"_trace/".to_vec();
    prefix.extend_from_slice(key);
    prefix.push(b'/');
    let keys = need_prefix(data, &prefix, function, act)?;
    let rows = crate::unit_records::fetch_listed(data, &keys, function, act)?;
    let mut out = Vec::new();
    for (tkey, bytes) in rows {
        let suffix = tkey.strip_prefix(prefix.as_slice()).unwrap_or_default();
        if suffix == b"removed" || suffix.is_empty() || !suffix.iter().all(u8::is_ascii_digit) {
            continue;
        }
        let Ok(rec) = store_text::parse(&bytes) else {
            continue;
        };
        let version_raw = rec.value(b"version");
        let version = std::str::from_utf8(&version_raw)
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .or_else(|| {
                std::str::from_utf8(suffix)
                    .ok()
                    .and_then(|s| s.parse().ok())
            })
            .unwrap_or(0);
        out.push(TraceView {
            version,
            at: rec.value(b"at"),
            change: rec.value(b"change"),
            why: rec.value(b"why"),
            part: rec.value(b"part"),
            whole: rec
                .field(b"whole")
                .map(|f| f.body.clone())
                .unwrap_or_default(),
        });
    }
    out.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.version.cmp(&b.version)));
    Ok(out)
}

fn trace_before(trace: &TraceView, part: &[u8]) -> Vec<u8> {
    let old_bytes = trace.whole.clone();
    let Ok(old) = store_text::parse(&old_bytes) else {
        return trace.whole.clone();
    };
    if !part.is_empty() {
        return part_before(&old, part);
    }
    let summary = record_summary_for_key_bytes(&old);
    if summary.is_empty() {
        one_line_join(&old_bytes)
    } else {
        summary
    }
}

/// One field's display for a history before value, or `none` when the field stood empty.
fn display_or_none(rec: &Record, f: &Field) -> Vec<u8> {
    let display = display_field_value(rec, f);
    if display.is_empty() {
        rt::none().to_vec()
    } else {
        display
    }
}

/// What stood in the named part of one old record, or `none` where that part stood empty.
fn part_before(old: &Record, part: &[u8]) -> Vec<u8> {
    if part == b"refs" {
        let refs = old.values(b"ref");
        if refs.is_empty() {
            return rt::none().to_vec();
        }
        return join_bytes(&refs, b", ");
    }
    if let Some(f) = old.field(part) {
        return display_or_none(old, f);
    }
    let base_part = crate::entry_text::base_part_label(part);
    if base_part != part {
        if let Some(f) = old.field(base_part) {
            return display_or_none(old, f);
        }
    }
    if let Some(rest) = part.strip_prefix(rt::PLAN_LINE_PREFIX) {
        let line_no = std::str::from_utf8(rest)
            .ok()
            .and_then(|s| s.parse::<usize>().ok());
        if let Some(n) = line_no {
            let lines = old
                .field(b"plan")
                .filter(|f| f.shape == Shape::Block)
                .and_then(|f| parse_plan(&f.body).ok())
                .unwrap_or_default();
            if let Some(line) = lines.get(n.saturating_sub(1)) {
                let mut out = if line.ticked {
                    b"[x] ".to_vec()
                } else {
                    b"[ ] ".to_vec()
                };
                out.extend_from_slice(&line.text);
                return out;
            }
            return rt::none().to_vec();
        }
    }
    rt::none().to_vec()
}

/// The status a status move left behind, with the why read from the new record's own field:
/// `dropped: <dropped_why>`, `let go: <why or left_why>`, `withdrawn: <withdrawn_why>`.
fn status_move_phrase(old: &Record, new: Option<&Record>, change: &[u8], why: &[u8]) -> Vec<u8> {
    let Some(new) = new else {
        return rt::change_phrase(change, why);
    };
    if old.value(b"status") == new.value(b"status") {
        return rt::change_phrase(change, why);
    }
    let (act, reason): (&[u8], Vec<u8>) = match new.value(b"status").as_slice() {
        b"dropped" => (rt::status_act_dropped(), new.value(b"dropped_why")),
        b"withdrawn" => (rt::status_act_withdrawn(), new.value(b"withdrawn_why")),
        b"let_go" => {
            let w = if !new.value(b"why").is_empty() {
                new.value(b"why")
            } else {
                let left = new.value(b"left_why");
                left.strip_prefix(rt::LEFT_LET_GO_PREFIX)
                    .unwrap_or(&left)
                    .to_vec()
            };
            (rt::status_act_let_go(), w)
        }
        b"left" => {
            let left = new.value(b"left_why");
            (
                rt::status_act_let_go(),
                left.strip_prefix(rt::LEFT_LET_GO_PREFIX)
                    .unwrap_or(&left)
                    .to_vec(),
            )
        }
        _ => return rt::change_phrase(change, why),
    };
    let plain = unit_text::said_plain(&reason).to_vec();
    rt::status_move_phrase(act, &plain)
}

/// The non-mechanical field names whose shape, values, or body differ between two records, in
/// the old record's field order and then any new-only field.
fn changed_fields(old: &Record, new: &Record) -> Vec<Vec<u8>> {
    let mut names: Vec<Vec<u8>> = Vec::new();
    for f in &old.fields {
        if mechanical(&f.name) || names.contains(&f.name) {
            continue;
        }
        names.push(f.name.clone());
    }
    for f in &new.fields {
        if mechanical(&f.name) || names.contains(&f.name) {
            continue;
        }
        names.push(f.name.clone());
    }
    let mut changed = Vec::new();
    for name in names {
        let of = old.field(&name);
        let nf = new.field(&name);
        let same = match (of, nf) {
            (None, None) => true,
            (Some(a), Some(b)) => a.shape == b.shape && a.values == b.values && a.body == b.body,
            _ => false,
        };
        if !same {
            changed.push(name);
        }
    }
    changed
}

fn brief_body_of(rec: &Record) -> Vec<u8> {
    rec.field(b"brief")
        .map(|f| f.body.clone())
        .unwrap_or_default()
}

fn report_body_of(rec: &Record) -> Vec<u8> {
    rec.field(b"report")
        .map(|f| f.body.clone())
        .unwrap_or_default()
}

fn brief_value_of(rec: &Record, key: &[u8]) -> Vec<u8> {
    let values: Vec<Vec<u8>> = record_brief(rec)
        .into_iter()
        .filter(|l| l.key == key)
        .map(|l| l.value)
        .collect();
    join_bytes(&values, b", ")
}

fn nonempty_or_none(v: Vec<u8>) -> Vec<u8> {
    if v.is_empty() {
        rt::none().to_vec()
    } else {
        v
    }
}

/// A block body's lines flattened onto one line: whitespace trimmed, a single blank between
/// non-empty lines.
fn one_line_flat(v: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for line in v.split(|&c| c == b'\n') {
        let t = line.trim_ascii();
        if t.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(b' ');
        }
        out.extend_from_slice(t);
    }
    out
}

fn record_summary_for_key_bytes(rec: &Record) -> Vec<u8> {
    for name in [
        b"objective".as_slice(),
        b"statement",
        b"text",
        b"what",
        b"for",
        b"title",
    ] {
        let v = rec.value(name);
        if !v.is_empty() {
            return first_line(&v);
        }
    }
    Vec::new()
}

struct HistoryBuilt {
    target: Target,
    traces: Vec<TraceView>,
    current_rec: Option<Record>,
}

/// Whether an address names another owner than the unit and the store: its prefix before `#`.
fn other_owner(raw: &[u8]) -> Option<&[u8]> {
    let at = raw.iter().position(|&c| c == b'#')?;
    let owner = &raw[..at];
    if owner == b"unit" || owner == b"store" {
        None
    } else {
        Some(owner)
    }
}

fn build_history(job: &RecordJob, data: &Data) -> Result<HistoryBuilt, Decision> {
    let raw = job.operand(0).unwrap_or(b"");
    if let Some(owner) = other_owner(raw) {
        return Err(refuse(
            HISTORY,
            ERR_ENTITY_NOT_FOUND,
            rt::history_other_owner(raw, owner),
        ));
    }
    let target = match resolve_finding_target(data, raw, HISTORY)? {
        Some(t) => Some(t),
        None => parse_target(raw),
    };
    let Some(target) = target else {
        if let Some(key) = old_document_address(raw) {
            if need_value(data, &key, HISTORY)?.is_some() {
                return Err(refuse(
                    HISTORY,
                    ERR_SCHEMA_VIOLATION,
                    rt::old_document_stands(HISTORY_ACT, &key),
                ));
            }
        }
        return Err(refuse(
            HISTORY,
            ERR_ENTITY_NOT_FOUND,
            rt::history_names_nothing(raw),
        ));
    };
    let current_rec = match fetch_target(data, &target, HISTORY, HISTORY_ACT)? {
        Some(FetchedTarget::Present { rec, .. }) => Some(rec),
        Some(FetchedTarget::UnwrittenReport { target }) => {
            return Err(refuse_unwritten_report(HISTORY, HISTORY_ACT, &target))
        }
        Some(FetchedTarget::Removed { .. }) => None,
        None => {
            return Err(refuse(
                HISTORY,
                ERR_ENTITY_NOT_FOUND,
                rt::history_names_nothing(raw),
            ))
        }
    };
    let traces = list_traces(data, &target.key, HISTORY, HISTORY_ACT)?;
    Ok(HistoryBuilt {
        target,
        traces,
        current_rec,
    })
}

/// Decide `ctx unit history`: fetch the target and its traces in place.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_history(job: &RecordJob, data: &Data) -> Decision {
    match build_history(job, data) {
        Ok(_) => Decision::Planned(Plan::read()),
        Err(d) => d,
    }
}

/// One lane part's history slot label and before value from the old lane record, or None when
/// the trace did not change that part.
fn lane_part_history(
    trace: &TraceView,
    old: &Record,
    new: &Record,
    kind: TargetKind,
    section: Option<&[u8]>,
) -> Option<(Vec<u8>, Vec<u8>)> {
    match kind {
        TargetKind::LaneBrief => {
            let old_body = brief_body_of(old);
            let new_body = brief_body_of(new);
            if old_body == new_body && trace.part != b"brief" {
                return None;
            }
            Some((
                b"brief".to_vec(),
                nonempty_or_none(one_line_flat(&old_body)),
            ))
        }
        TargetKind::LaneBriefSection => {
            let key = section.unwrap_or(b"");
            let old_v = brief_value_of(old, key);
            let new_v = brief_value_of(new, key);
            if old_v == new_v {
                return None;
            }
            let mut slot = b"brief/".to_vec();
            slot.extend_from_slice(key);
            Some((slot, nonempty_or_none(old_v)))
        }
        TargetKind::LaneReport => {
            let old_body = report_body_of(old);
            let new_body = report_body_of(new);
            if old_body == new_body && trace.part != b"report" {
                return None;
            }
            Some((
                b"report".to_vec(),
                nonempty_or_none(one_line_flat(&old_body)),
            ))
        }
        TargetKind::LaneReportSection => {
            let want = section.unwrap_or(b"");
            let old_text = report_section_text(old, want).unwrap_or_default();
            let new_text = report_section_text(new, want).unwrap_or_default();
            if old_text == new_text {
                return None;
            }
            let mut slot = b"report/".to_vec();
            slot.extend_from_slice(want);
            Some((slot, nonempty_or_none(one_line_flat(&old_text))))
        }
        _ => None,
    }
}

/// A whole lane's history line: the part that changed between two lane records, brief first,
/// then report.
fn lane_whole_history(trace: &TraceView, old: &Record, new: &Record) -> Option<(Vec<u8>, Vec<u8>)> {
    let old_brief = brief_body_of(old);
    if old_brief != brief_body_of(new) || trace.part == b"brief" {
        return Some((
            b"brief".to_vec(),
            nonempty_or_none(one_line_flat(&old_brief)),
        ));
    }
    let old_report = report_body_of(old);
    if old_report != report_body_of(new) || trace.part == b"report" {
        return Some((
            b"report".to_vec(),
            nonempty_or_none(one_line_flat(&old_report)),
        ));
    }
    None
}

/// Answer `ctx unit history` after its read decision.
pub fn answer_history(
    job: &RecordJob,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let built = build_history(job, data).ok()?;
    let mut out = rt::history_head(&built.target.address);
    for t in &built.traces {
        let time = rt::event_time_utc(&format_minute(&t.at));
        let old_rec = store_text::parse(&t.whole).ok();
        let next_rec = built
            .traces
            .iter()
            .find(|u| u.version == t.version.saturating_add(1))
            .and_then(|u| store_text::parse(&u.whole).ok())
            .or_else(|| built.current_rec.clone());
        if matches!(
            built.target.kind,
            TargetKind::LaneBrief
                | TargetKind::LaneBriefSection
                | TargetKind::LaneReport
                | TargetKind::LaneReportSection
        ) {
            let (Some(old), Some(new)) = (old_rec.as_ref(), next_rec.as_ref()) else {
                continue;
            };
            let Some((label, before)) = lane_part_history(
                t,
                old,
                new,
                built.target.kind,
                built.target.section.as_deref(),
            ) else {
                continue;
            };
            let slot = rt::history_slot(Some(&label));
            let phrase = rt::change_phrase(&t.change, &t.why);
            out.extend_from_slice(&rt::history_line_with(&time, &slot, &phrase, &before));
            continue;
        }
        let mut part = t.part.clone();
        let mut status_move = false;
        if part.is_empty() {
            let before_status = old_rec.as_ref().map(|r| r.value(b"status"));
            let after_status = next_rec.as_ref().map(|r| r.value(b"status"));
            if before_status.is_some() && after_status.is_some() && before_status != after_status {
                part = b"status".to_vec();
                status_move = true;
            }
        }
        let (part_label, before) = if built.target.kind == TargetKind::Lane {
            match (old_rec.as_ref(), next_rec.as_ref()) {
                (Some(old), Some(new)) => match lane_whole_history(t, old, new) {
                    Some((label, before)) => (Some(label), before),
                    None => {
                        let before = trace_before(t, &part);
                        (
                            if part.is_empty() {
                                None
                            } else {
                                Some(part.clone())
                            },
                            before,
                        )
                    }
                },
                _ => {
                    let before = trace_before(t, &part);
                    (
                        if part.is_empty() {
                            None
                        } else {
                            Some(part.clone())
                        },
                        before,
                    )
                }
            }
        } else {
            let before = trace_before(t, &part);
            (
                if part.is_empty() {
                    None
                } else {
                    Some(part.clone())
                },
                before,
            )
        };
        let slot = rt::history_slot(part_label.as_deref());
        let phrase = if status_move {
            match old_rec.as_ref() {
                Some(old) => status_move_phrase(old, next_rec.as_ref(), &t.change, &t.why),
                None => rt::change_phrase(&t.change, &t.why),
            }
        } else {
            rt::change_phrase(&t.change, &t.why)
        };
        out.extend_from_slice(&rt::history_line_with(&time, &slot, &phrase, &before));
    }
    Some(record_answer(HISTORY, out, Vec::new()))
}

/// Parse store trace rows (key and bytes) into the ordered trace views history prints.
fn store_trace_views(trace_rows: &[(Vec<u8>, Vec<u8>)]) -> Vec<TraceView> {
    let mut out = Vec::new();
    for (tkey, bytes) in trace_rows {
        let suffix = tkey.rsplit(|&c| c == b'/').next().unwrap_or(tkey);
        if suffix == b"removed" || suffix.is_empty() || !suffix.iter().all(u8::is_ascii_digit) {
            continue;
        }
        let Ok(rec) = store_text::parse(bytes) else {
            continue;
        };
        let version_raw = rec.value(b"version");
        let version = std::str::from_utf8(&version_raw)
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .or_else(|| {
                std::str::from_utf8(suffix)
                    .ok()
                    .and_then(|s| s.parse().ok())
            })
            .unwrap_or(0);
        out.push(TraceView {
            version,
            at: rec.value(b"at"),
            change: rec.value(b"change"),
            why: rec.value(b"why"),
            part: rec.value(b"part"),
            whole: rec
                .field(b"whole")
                .map(|f| f.body.clone())
                .unwrap_or_default(),
        });
    }
    out.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.version.cmp(&b.version)));
    out
}

/// The field-diff history of one store record or store declaration record: each trace's old
/// record compared with the next record (or the standing one) field by field and on its ref
/// lines, one line per changed field naming what stood in it; a removal trace is not printed as
/// a not-said line, the removed act ending the history instead; a declaration standing with no
/// traces answers `no traces`.
///
/// # Errors
///
/// Returns the refusal for a missing address or a malformed standing removal record.
pub(crate) fn record_history_lines(
    raw: &[u8],
    key: &[u8],
    current: Option<&[u8]>,
    trace_rows: &[(Vec<u8>, Vec<u8>)],
    removed_bytes: Option<&[u8]>,
    declaration: bool,
) -> Result<Vec<u8>, Box<Refusal>> {
    let traces = store_trace_views(trace_rows);
    let removed = removed_answer(HISTORY, key, removed_bytes)?;
    let present = current.is_some();
    if !present && removed.is_none() && traces.is_empty() {
        let t = rt::history_names_nothing(raw);
        return Err(Box::new(crate::unit_records::command_refusal(
            HISTORY,
            ERR_ENTITY_NOT_FOUND,
            &t.act,
            &t.why,
            &t.next,
        )));
    }
    let current_rec = current.and_then(|bytes| store_text::parse(bytes).ok());
    let mut out = rt::history_head(raw);
    let mut lines = 0usize;
    for (i, t) in traces.iter().enumerate() {
        let Ok(old) = store_text::parse(&t.whole) else {
            continue;
        };
        let time = rt::event_time_utc(&format_minute(&t.at));
        let removal_act =
            !declaration && t.change == b"not_said" && t.part.is_empty() && !t.why.is_empty();
        if removal_act {
            if removed.is_some() {
                continue;
            }
            out.extend_from_slice(&rt::history_removed_line(&t.at, &t.why));
            lines += 1;
            continue;
        }
        let new_rec = traces
            .get(i + 1)
            .and_then(|n| store_text::parse(&n.whole).ok())
            .or_else(|| current_rec.clone())
            .unwrap_or_default();
        let changed = changed_fields(&old, &new_rec);
        if changed.is_empty() {
            let slot = rt::history_slot(if t.part.is_empty() {
                None
            } else {
                Some(&t.part)
            });
            let before = if t.part.is_empty() {
                rt::none().to_vec()
            } else {
                part_before(&old, &t.part)
            };
            let phrase = rt::change_phrase(&t.change, &t.why);
            out.extend_from_slice(&rt::history_line_with(&time, &slot, &phrase, &before));
            lines += 1;
            continue;
        }
        for name in changed {
            let before = match old.field(&name) {
                Some(f) => display_or_none(&old, f),
                None => rt::none().to_vec(),
            };
            let label = rt::field_label_owned(&name);
            let slot = rt::history_slot(Some(&label));
            let phrase = if declaration && name == b"state" && new_rec.value(b"state") == b"dropped"
            {
                let why = unit_text::said_plain(&t.why).to_vec();
                rt::status_move_phrase(rt::status_act_dropped(), &why)
            } else {
                rt::change_phrase(&t.change, &t.why)
            };
            out.extend_from_slice(&rt::history_line_with(&time, &slot, &phrase, &before));
            lines += 1;
        }
    }
    if let Some(r) = removed {
        out.extend_from_slice(&rt::history_removed_line(&r.at, &r.why));
        lines += 1;
    }
    if declaration && lines == 0 && present {
        out.extend_from_slice(&rt::history_no_traces_line());
    }
    Ok(out)
}

/// Answer `ctx unit history store#<container>/<id>` from the store's own record, traces, and fixed
/// removal record: its version traces in order, each changed field and ref line named with what
/// stood in it, and a removed record's when and why. A store address with neither a standing
/// record, a trace, nor a removal record names nothing. Pure over the bytes handed in; the app
/// fetches the store's rows.
///
/// # Errors
///
/// Returns the refusal for a missing address or a malformed standing removal record.
pub fn store_history_lines(
    raw: &[u8],
    key: &[u8],
    current: Option<&[u8]>,
    trace_rows: &[(Vec<u8>, Vec<u8>)],
    removed_bytes: Option<&[u8]>,
) -> Result<Vec<u8>, Box<Refusal>> {
    record_history_lines(raw, key, current, trace_rows, removed_bytes, false)
}

/// Whether a finding record still stands: neither withdrawn nor replaced.
fn finding_stands(rec: &Record) -> bool {
    !matches!(rec.value(b"status").as_slice(), b"replaced" | b"withdrawn")
}

/// The finding list's text form: every finding with its status, or only the ones that stand when
/// `active_only` is set. The block carries the FINDINGS section header the load's block uses.
pub fn finding_list_text(rows: &[KeyedRecord], active_only: bool) -> Vec<u8> {
    let selected: Vec<&KeyedRecord> = rows
        .iter()
        .filter(|(_, _, rec)| !active_only || finding_stands(rec))
        .collect();
    let mut out = Vec::new();
    out.extend_from_slice(&lt::sec_findings());
    out.push(b'\n');
    if selected.is_empty() {
        out.extend_from_slice(&lt::none_line());
        out.push(b'\n');
        return out;
    }
    for (key, _, rec) in selected {
        for line in crate::unit_records::load::finding_lines(&last_segment(key), rec) {
            out.extend_from_slice(&line);
            out.push(b'\n');
        }
    }
    out
}

/// The finding list's JSON form: `{"unit":..., "findings":[...]}`, every finding with its status
/// or only the standing ones when `active_only` is set.
pub fn finding_list_json(unit: &[u8], rows: &[KeyedRecord], active_only: bool) -> Vec<u8> {
    let items: Vec<Vec<u8>> = rows
        .iter()
        .filter(|(_, _, rec)| !active_only || finding_stands(rec))
        .map(|(key, _, rec)| crate::unit_records::load::json_finding(&last_segment(key), rec))
        .collect();
    let mut out = b"{\"unit\":".to_vec();
    out.extend_from_slice(&jstr(unit));
    out.extend_from_slice(b",\"findings\":[");
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push(b',');
        }
        out.extend_from_slice(item);
    }
    out.extend_from_slice(b"]}\n");
    out
}

// ---------------------------------------------------------------- refers

/// Which units' records a read fetches: the active units, one named unit, or every unit.
#[derive(Clone, Copy)]
enum RecordScope<'a> {
    Active,
    One(&'a [u8]),
    All,
}

/// The records of the units in scope, in the listing's key order.
///
/// The namespace is listed once for its keys. The unit records are read first where the scope
/// needs their status: the active scope fetches every bare unit record and keeps the active units,
/// the one-unit scope keeps the named unit alone without reading another unit's record, and the
/// every-unit scope reads everything but the declarations and traces. Each unit in scope then has
/// its own keys fetched once, the unit records already read reused, under the loop's size budget.
fn load_scoped_records(
    data: &Data,
    scope: RecordScope<'_>,
    function: Function,
    act: &[u8],
) -> Result<Vec<(Vec<u8>, Record)>, Decision> {
    let listed = need_prefix(data, b"", function, act)?;
    let keys: Vec<Vec<u8>> = listed
        .into_iter()
        .filter(|k| !k.starts_with(b"_decl") && !k.starts_with(b"_trace"))
        .collect();
    let mut fetched: std::collections::HashMap<Vec<u8>, Vec<u8>> = std::collections::HashMap::new();
    let selected: Vec<Vec<u8>> = match scope {
        RecordScope::All => {
            let rows = crate::unit_records::fetch_listed(data, &keys, function, act)?;
            let mut out = Vec::new();
            for (key, bytes) in rows {
                let rec = parsed(&bytes, function, act)?;
                out.push((key, rec));
            }
            return Ok(out);
        }
        RecordScope::One(unit) => {
            if keys
                .iter()
                .any(|k| !k.contains(&b'/') && k.as_slice() == unit)
            {
                vec![unit.to_vec()]
            } else {
                Vec::new()
            }
        }
        RecordScope::Active => {
            let unit_keys: Vec<Vec<u8>> = keys
                .iter()
                .filter(|k| !k.contains(&b'/'))
                .cloned()
                .collect();
            let rows = crate::unit_records::fetch_listed(data, &unit_keys, function, act)?;
            let mut active = Vec::new();
            for (key, bytes) in rows {
                let rec = parsed(&bytes, function, act)?;
                if rec.value(b"status") == b"active" {
                    active.push(key.clone());
                }
                fetched.insert(key, bytes);
            }
            active
        }
    };
    if selected.is_empty() {
        return Ok(Vec::new());
    }
    let scoped: Vec<Vec<u8>> = keys
        .into_iter()
        .filter(|k| {
            selected.iter().any(|u| {
                k.as_slice() == u.as_slice()
                    || (k.starts_with(u.as_slice()) && k.get(u.len()) == Some(&b'/'))
            })
        })
        .collect();
    let to_fetch: Vec<Vec<u8>> = scoped
        .iter()
        .filter(|k| !fetched.contains_key(k.as_slice()))
        .cloned()
        .collect();
    let rows = crate::unit_records::fetch_listed(data, &to_fetch, function, act)?;
    for (key, bytes) in rows {
        fetched.insert(key, bytes);
    }
    let mut out = Vec::new();
    for key in scoped {
        let Some(bytes) = fetched.get(key.as_slice()) else {
            continue;
        };
        let rec = parsed(bytes, function, act)?;
        out.push((key, rec));
    }
    Ok(out)
}

fn want_ref(r: &[u8], target: &[u8]) -> bool {
    if target.starts_with(b"file#") && r.starts_with(&[target, b"#"].concat()) {
        return true;
    }
    r == target
        || r.starts_with(&[target, b"/"].concat())
        || canonical_ref_form(r) == canonical_ref_form(target)
}

fn key_container_id(unit: &[u8], key: &[u8]) -> (&'static [u8], Vec<u8>) {
    if key == unit {
        return (b"unit", unit.to_vec());
    }
    let uprefix = [unit, b"/"].concat();
    let rest = key.strip_prefix(uprefix.as_slice()).unwrap_or(key);
    let segs: Vec<&[u8]> = rest.split(|&c| c == b'/').collect();
    match segs.as_slice() {
        [b"scope", id] => (b"scope", (*id).to_vec()),
        [b"note", id] => (b"note", (*id).to_vec()),
        [b"wait", id] => (b"wait", (*id).to_vec()),
        [b"finding", id] => (b"finding", (*id).to_vec()),
        [b"entry", id] => (b"entry", (*id).to_vec()),
        [b"lane", id] => (b"lane", (*id).to_vec()),
        [b"lane", lane, b"journal", slug] => {
            let mut id = (*lane).to_vec();
            id.push(b'/');
            id.extend_from_slice(slug);
            (b"journal", id)
        }
        [other, ..] => {
            let kind: &'static [u8] = match *other {
                b"scope" => b"scope",
                b"note" => b"note",
                b"wait" => b"wait",
                b"finding" => b"finding",
                b"entry" => b"entry",
                b"lane" => b"lane",
                _ => b"record",
            };
            (kind, last_segment(key))
        }
        [] => (b"record", key.to_vec()),
    }
}

fn active_unit_scope(records: &[(Vec<u8>, Record)], all: bool) -> Vec<Vec<u8>> {
    let mut units: Vec<Vec<u8>> = Vec::new();
    for (key, rec) in records {
        if key.contains(&b'/') {
            continue;
        }
        let include = all || rec.value(b"status") == b"active";
        if include && !units.contains(key) {
            units.push(key.clone());
        }
    }
    units.sort();
    units
}

fn unit_scope_contains(scope: &[Vec<u8>], unit: &[u8]) -> bool {
    scope.iter().any(|u| u.as_slice() == unit)
}

struct RefersBuilt {
    target: Vec<u8>,
    all: bool,
    text_addresses: Vec<Vec<u8>>,
    unit_referrers: Vec<Vec<u8>>,
    rows: Vec<rt::RefRow>,
    json: bool,
}

fn build_refers(job: &RecordJob, data: &Data) -> Result<RefersBuilt, Decision> {
    let raw = job.operand(0).unwrap_or(b"");
    let Some(full) = crate::unit_records::parse_address(raw) else {
        return Err(refuse(
            REFERS,
            ERR_ENTITY_NOT_FOUND,
            rt::refers_names_nothing(raw),
        ));
    };
    let all = job.has_flag(b"all");
    let json = job.json || job.has_flag(b"json");
    // The target must name something; a unit target answers under its canonical address while
    // matching stored references written in either the old or the canonical spelling.
    let mut canonical = raw.to_vec();
    if full.owner == b"unit" {
        let target = match resolve_finding_target(data, raw, REFERS)? {
            Some(t) => Some(t),
            None => parse_target(raw),
        };
        let Some(target) = target else {
            if let Some(key) = old_document_address(raw) {
                if need_value(data, &key, REFERS)?.is_some() {
                    return Err(refuse(
                        REFERS,
                        ERR_SCHEMA_VIOLATION,
                        rt::old_document_stands(REFERS_ACT, &key),
                    ));
                }
            }
            return Err(refuse(
                REFERS,
                ERR_ENTITY_NOT_FOUND,
                rt::refers_names_nothing(raw),
            ));
        };
        match fetch_target(data, &target, REFERS, REFERS_ACT)? {
            Some(_) => {}
            None => {
                return Err(refuse(
                    REFERS,
                    ERR_ENTITY_NOT_FOUND,
                    rt::refers_names_nothing(raw),
                ))
            }
        }
        canonical = target.address.clone();
    } else {
        let Ok(rf) = Ref::new(raw) else {
            return Err(refuse(
                REFERS,
                ERR_ENTITY_NOT_FOUND,
                rt::refers_names_nothing(raw),
            ));
        };
        match data.address(&rf) {
            None => return Err(Decision::Lacked(Lacked::Address { address: rf })),
            Some(Ok(AddressOutcome::Seen)) => {}
            Some(Err(f)) => {
                return Err(Decision::refused(Refusal::unreadable(
                    REFERS,
                    f.call,
                    f.failed.clone(),
                )))
            }
            Some(Ok(_)) => {
                return Err(refuse(
                    REFERS,
                    ERR_ENTITY_NOT_FOUND,
                    rt::refers_names_nothing(raw),
                ))
            }
        }
    }
    let record_scope = if all {
        RecordScope::All
    } else {
        RecordScope::Active
    };
    let records = load_scoped_records(data, record_scope, REFERS, REFERS_ACT)?;
    let scope = active_unit_scope(&records, all);
    let canonical_path = canonical
        .strip_prefix(b"unit#")
        .unwrap_or(&canonical)
        .to_vec();
    let is_unit_target = full.owner == b"unit" && !canonical_path.contains(&b'/');
    let mut text_addresses: Vec<Vec<u8>> = Vec::new();
    let mut unit_referrers: Vec<Vec<u8>> = Vec::new();
    let mut rows: Vec<rt::RefRow> = Vec::new();
    for (key, rec) in &records {
        let Some(unit) = key.split(|&c| c == b'/').next() else {
            continue;
        };
        if !unit_scope_contains(&scope, unit) {
            continue;
        }
        let (kind, id) = key_container_id(unit, key);
        let addr = record_address(key);
        let mut values: Vec<Vec<u8>> = Vec::new();
        if let Some(f) = rec.field(b"ref") {
            values.extend(f.values.clone());
        }
        for name in store_text::REFERENCE_FIELDS {
            if let Some(f) = rec.field(name.as_bytes()) {
                values.extend(f.values.clone());
            }
        }
        if key.as_slice() == unit {
            if let Some(f) = rec.field(b"ref_units") {
                for v in &f.values {
                    if is_unit_target {
                        if v == raw || v == &canonical {
                            if !unit_referrers.iter().any(|u| u.as_slice() == unit) {
                                unit_referrers.push(unit.to_vec());
                            }
                            rows.push(rt::RefRow {
                                unit: unit.to_vec(),
                                kind: b"unit",
                                id: unit.to_vec(),
                                reference: v.clone(),
                            });
                            if !text_addresses
                                .iter()
                                .any(|a| a.as_slice() == addr.as_slice())
                            {
                                text_addresses.push(addr.clone());
                            }
                        }
                    } else if want_ref(v, raw) || want_ref(v, &canonical) {
                        rows.push(rt::RefRow {
                            unit: unit.to_vec(),
                            kind: b"unit",
                            id: unit.to_vec(),
                            reference: v.clone(),
                        });
                        if !text_addresses
                            .iter()
                            .any(|a| a.as_slice() == addr.as_slice())
                        {
                            text_addresses.push(addr.clone());
                        }
                    }
                }
            }
        }
        for v in values {
            if want_ref(&v, raw) || want_ref(&v, &canonical) {
                rows.push(rt::RefRow {
                    unit: unit.to_vec(),
                    kind,
                    id: id.clone(),
                    reference: v,
                });
                if !text_addresses
                    .iter()
                    .any(|a| a.as_slice() == addr.as_slice())
                {
                    text_addresses.push(addr.clone());
                }
            }
        }
    }
    if rows.is_empty() && unit_referrers.is_empty() {
        let closed_unit = if !all && full.owner == b"unit" {
            let unit_part = canonical_path
                .split(|&c| c == b'/')
                .next()
                .unwrap_or(&canonical_path);
            match load_unit(data, unit_part, REFERS, REFERS_ACT)? {
                Some(u) => u.rec.value(b"status") == b"closed",
                None => false,
            }
        } else {
            false
        };
        return Err(refuse(
            REFERS,
            ERR_ENTITY_NOT_FOUND,
            if closed_unit {
                rt::refers_nothing_refers_closed(&canonical)
            } else {
                rt::refers_nothing_refers(&canonical)
            },
        ));
    }
    Ok(RefersBuilt {
        target: canonical,
        all,
        text_addresses,
        unit_referrers,
        rows,
        json,
    })
}

/// Decide `ctx unit refers`: fetch the namespace and check the target names something.
///
/// # Errors
///
/// Returns the refusal or the group, prefix, or address lack the loop must answer first.
pub fn decide_refers(job: &RecordJob, data: &Data) -> Decision {
    let _ = job;
    match build_refers(job, data) {
        Ok(_) => Decision::Planned(Plan::read()),
        Err(d) => d,
    }
}

/// Answer `ctx unit refers` after its read decision.
pub fn answer_refers(
    job: &RecordJob,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let built = build_refers(job, data).ok()?;
    let _ = built.all;
    let out = if built.json {
        rt::refers_json(&built.target, &built.unit_referrers, &built.rows)
    } else {
        let mut out = rt::refers_head(&built.target);
        for a in &built.text_addresses {
            out.extend_from_slice(&rt::refers_row(a));
        }
        out
    };
    Some(record_answer(REFERS, out, Vec::new()))
}

// ---------------------------------------------------------------- events

struct TraceRec {
    version: u64,
    at: Vec<u8>,
    change: Vec<u8>,
    why: Vec<u8>,
    part: Vec<u8>,
    whole: Vec<u8>,
    record_key: Vec<u8>,
}

fn container_of_key(unit: &[u8], key: &[u8]) -> Option<&'static [u8]> {
    if key == unit {
        return Some(b"unit");
    }
    let uprefix = [unit, b"/"].concat();
    let rest = key.strip_prefix(uprefix.as_slice())?;
    let segs: Vec<&[u8]> = rest.split(|&c| c == b'/').collect();
    match segs.as_slice() {
        [b"scope", _] => Some(b"scope"),
        [b"note", _] => Some(b"note"),
        [b"wait", _] => Some(b"wait"),
        [b"finding", _] => Some(b"finding"),
        [b"entry", _] => Some(b"entry"),
        [b"lane", _] => Some(b"lane"),
        [b"lane", _, b"journal", _] => Some(b"journal"),
        _ => None,
    }
}

fn unit_traces(
    data: &Data,
    unit: &[u8],
    function: Function,
    act: &[u8],
) -> Result<Vec<TraceRec>, Decision> {
    let prefix = [b"_trace/", unit, b"/"].concat();
    let keys = need_prefix(data, &prefix, function, act)?;
    let rows = crate::unit_records::fetch_listed(data, &keys, function, act)?;
    let mut out = Vec::new();
    for (_key, bytes) in rows {
        let Ok(rec) = store_text::parse(&bytes) else {
            continue;
        };
        let record_field = rec.value(b"record");
        let record_key = record_field
            .strip_prefix(b"unit#")
            .unwrap_or(&record_field)
            .to_vec();
        if record_key.is_empty() {
            continue;
        }
        let version = std::str::from_utf8(&rec.value(b"version"))
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        out.push(TraceRec {
            version,
            at: rec.value(b"at"),
            change: rec.value(b"change"),
            why: rec.value(b"why"),
            part: rec.value(b"part"),
            whole: rec
                .field(b"whole")
                .map(|f| f.body.clone())
                .unwrap_or_default(),
            record_key,
        });
    }
    Ok(out)
}

fn why_from_left(left: &[u8], prefix: &[u8]) -> Vec<u8> {
    left.strip_prefix(prefix).unwrap_or(left).to_vec()
}

fn plan_lines(rec: &Record) -> Vec<crate::unit_records::PlanLine> {
    rec.field(b"plan")
        .filter(|f| f.shape == Shape::Block)
        .and_then(|f| parse_plan(&f.body).ok())
        .unwrap_or_default()
}

struct EventLine {
    time: Vec<u8>,
    sort_time: Vec<u8>,
    key: Vec<u8>,
    version: u64,
    seq: usize,
    body: Vec<u8>,
}

fn collect_events(
    unit: &[u8],
    records: &[(Vec<u8>, Record)],
    traces: &[TraceRec],
) -> Vec<EventLine> {
    // Each record key's traces by version.
    let mut by_key: std::collections::HashMap<Vec<u8>, Vec<&TraceRec>> =
        std::collections::HashMap::new();
    for t in traces {
        by_key.entry(t.record_key.clone()).or_default().push(t);
    }
    for list in by_key.values_mut() {
        list.sort_by_key(|t| t.version);
    }
    let mut events: Vec<EventLine> = Vec::new();
    let mut seq = 0usize;

    // Replacements map: new finding name -> replaced finding names.
    let mut replacements: std::collections::HashMap<Vec<u8>, Vec<Vec<u8>>> =
        std::collections::HashMap::new();
    let mut replaced_born: std::collections::HashMap<Vec<u8>, Vec<u8>> =
        std::collections::HashMap::new();
    for (key, rec) in records {
        if container_of_key(unit, key) != Some(b"finding") {
            continue;
        }
        let succ = rec.value(b"successor");
        if succ.is_empty() {
            continue;
        }
        let succ_key = succ.strip_prefix(b"unit#").unwrap_or(&succ);
        if let Some(name) = succ_key.rsplit(|&c| c == b'/').next() {
            let old = last_segment(key);
            replaced_born.insert(old.clone(), rec.value(b"_born"));
            replacements.entry(name.to_vec()).or_default().push(old);
        }
    }
    for olds in replacements.values_mut() {
        olds.sort_by(|a, b| {
            let ba = replaced_born.get(a).cloned().unwrap_or_default();
            let bb = replaced_born.get(b).cloned().unwrap_or_default();
            bb.cmp(&ba).then_with(|| a.cmp(b))
        });
    }

    for (key, cur) in records {
        let Some(kind) = container_of_key(unit, key) else {
            continue;
        };
        let version = std::str::from_utf8(&cur.value(b"_version"))
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(1);
        let traces_for = by_key.get(key);
        let trace_of = |v: u64| -> Option<&TraceRec> {
            traces_for.and_then(|list| list.iter().find(|t| t.version == v).copied())
        };
        let birth_rec: Option<Record> = trace_of(1)
            .and_then(|t| store_text::parse(&t.whole).ok())
            .or_else(|| (version == 1).then(|| cur.clone()));
        let birth = birth_rec.as_ref().unwrap_or(cur);
        let birth_time = birth.value(b"_born");
        let addr = record_address(key);
        let name = last_segment(key);
        let mut push = |full: Vec<u8>, ver: u64, body: Vec<u8>| {
            seq += 1;
            events.push(EventLine {
                time: rt::event_time_utc(&format_minute(&full)),
                sort_time: full,
                key: key.clone(),
                version: ver,
                seq,
                body,
            });
        };
        if !birth_time.is_empty() {
            match kind {
                b"unit" => push(
                    birth_time.clone(),
                    0,
                    rt::ev_unit_begun(&first_line(&birth.value(b"objective"))),
                ),
                b"scope" => push(
                    birth_time.clone(),
                    0,
                    rt::ev_scope_begun(
                        &name,
                        birth.value(b"status") == b"waiting",
                        &first_line(&birth.value(b"objective")),
                    ),
                ),
                b"note" => {
                    let text = one_line_join(&birth.value(b"text"));
                    if !text.is_empty() {
                        push(birth_time.clone(), 0, rt::ev_note(&name, &text));
                    }
                }
                b"wait" => push(
                    birth_time.clone(),
                    0,
                    rt::ev_wait_on(&name, &birth.value(b"on"), &birth.value(b"for")),
                ),
                b"finding" => {
                    let statement = first_line(&birth.value(b"statement"));
                    let olds = replacements.get(&name).cloned().unwrap_or_default();
                    if olds.is_empty() {
                        push(
                            birth_time.clone(),
                            0,
                            rt::ev_finding_settled(&name, &statement),
                        );
                    } else {
                        push(
                            birth_time.clone(),
                            0,
                            rt::ev_finding_replaces(&name, &olds, &statement),
                        );
                    }
                }
                b"lane" => {
                    let goal = brief_goal(&record_brief(birth));
                    push(birth_time.clone(), 0, rt::ev_lane_delegated(&name, &goal));
                }
                b"journal" => {
                    let lprefix = [unit, b"/lane/"].concat();
                    let rest = key.strip_prefix(lprefix.as_slice()).unwrap_or(key);
                    let segs: Vec<&[u8]> = rest.split(|&c| c == b'/').collect();
                    if let [lane, b"journal", slug] = segs.as_slice() {
                        push(
                            birth_time.clone(),
                            0,
                            rt::ev_lane_journal(lane, slug, &first_line(&birth.value(b"what"))),
                        );
                    }
                }
                _ => {}
            }
        }
        for k in 1..version {
            let Some(trace) = trace_of(k) else {
                continue;
            };
            let Ok(old) = store_text::parse(&trace.whole) else {
                continue;
            };
            let new = if k + 1 < version {
                trace_of(k + 1)
                    .and_then(|t| store_text::parse(&t.whole).ok())
                    .unwrap_or_else(|| cur.clone())
            } else {
                cur.clone()
            };
            let time = trace.at.clone();
            let change = trace.change.clone();
            let why = trace.why.clone();
            let part = trace.part.clone();
            match kind {
                b"unit" => {
                    let os = old.value(b"status");
                    let ns = new.value(b"status");
                    if os != ns && ns == b"closed" {
                        push(time, k, rt::ev_unit_closed(&new.value(b"outcome")));
                    } else if os != ns && ns == b"active" {
                        push(time, k, rt::ev_reopened(&addr, &change, &why));
                    } else if !part.is_empty() {
                        push(time, k, rt::ev_updated(&addr, &part, &change, &why));
                    } else {
                        for f in &new.fields {
                            if mechanical(&f.name) || f.name == b"rhythm_stamp" {
                                continue;
                            }
                            let of = old.field(&f.name);
                            if of.map(|x| (x.shape, &x.values, &x.body))
                                != Some((f.shape, &f.values, &f.body))
                            {
                                push(time, k, rt::ev_updated(&addr, &f.name, &change, &why));
                                break;
                            }
                        }
                    }
                }
                b"scope" => {
                    let os = old.value(b"status");
                    let ns = new.value(b"status");
                    let old_plan = plan_lines(&old);
                    let new_plan = plan_lines(&new);
                    let plan_changed = old_plan != new_plan;
                    let plan_update_part = part.starts_with(b"plan") && change != b"not_said";
                    if os != ns {
                        match (os.as_slice(), ns.as_slice()) {
                            (b"waiting", b"in_hand") => {
                                push(time.clone(), k, rt::ev_scope_turned_to(&name))
                            }
                            (b"in_hand", b"waiting") => {
                                push(time.clone(), k, rt::ev_scope_parked(&name))
                            }
                            (_, b"concluded") => push(
                                time.clone(),
                                k,
                                rt::ev_scope_concluded(&name, &new.value(b"outcome")),
                            ),
                            (_, b"dropped") => push(
                                time.clone(),
                                k,
                                rt::ev_scope_dropped(&name, &new.value(b"dropped_why")),
                            ),
                            (b"concluded" | b"dropped", b"waiting" | b"in_hand") => {
                                push(time.clone(), k, rt::ev_reopened(&addr, &change, &why))
                            }
                            _ => push(
                                time.clone(),
                                k,
                                rt::ev_updated(&addr, b"status", &change, &why),
                            ),
                        }
                    }
                    if plan_changed && !plan_update_part {
                        let mut added: Vec<Vec<u8>> = Vec::new();
                        let mut ticked: Vec<Vec<u8>> = Vec::new();
                        for (i, line) in new_plan.iter().enumerate() {
                            match old_plan.get(i) {
                                None => added.push(line.text.clone()),
                                Some(o) => {
                                    if !o.ticked && line.ticked {
                                        ticked.push(line.text.clone());
                                    }
                                }
                            }
                        }
                        if !added.is_empty() {
                            push(time.clone(), k, rt::ev_plan_added(&name, &added));
                        }
                        if !ticked.is_empty() {
                            push(time.clone(), k, rt::ev_plan_ticked(&name, &ticked));
                        }
                    }
                    if plan_update_part || (!part.is_empty() && !plan_changed) {
                        push(time.clone(), k, rt::ev_updated(&addr, &part, &change, &why));
                    }
                }
                b"note" => {
                    let os = old.value(b"status");
                    let ns = new.value(b"status");
                    if os != ns && ns == b"let_go" {
                        let why_go = why_from_left(&new.value(b"left_why"), rt::LEFT_LET_GO_PREFIX);
                        push(time.clone(), k, rt::ev_note_let_go(&name, &why_go));
                    }
                    if !part.is_empty() {
                        push(time.clone(), k, rt::ev_updated(&addr, &part, &change, &why));
                    }
                }
                b"wait" => {
                    let os = old.value(b"status");
                    let ns = new.value(b"status");
                    if os != ns && ns == b"arrived" {
                        let what = crate::wire::wait_arrived_display(
                            &new.value(b"what"),
                            &new.value(b"finding"),
                        );
                        push(time.clone(), k, rt::ev_wait_arrived(&name, &what));
                    } else if os != ns && ns == b"let_go" {
                        push(
                            time.clone(),
                            k,
                            rt::ev_wait_let_go(&name, &new.value(b"why")),
                        );
                    }
                    if !part.is_empty() {
                        push(time.clone(), k, rt::ev_updated(&addr, &part, &change, &why));
                    }
                }
                b"finding" => {
                    let os = old.value(b"status");
                    let ns = new.value(b"status");
                    if os != ns && ns == b"withdrawn" {
                        push(
                            time.clone(),
                            k,
                            rt::ev_finding_withdrawn(&name, &new.value(b"withdrawn_why")),
                        );
                    }
                    if !part.is_empty() {
                        push(time.clone(), k, rt::ev_updated(&addr, &part, &change, &why));
                    }
                }
                b"lane" => {
                    let old_report = old
                        .field(b"report")
                        .filter(|f| f.shape == Shape::Block)
                        .and_then(|f| parse_report(&f.body).ok())
                        .unwrap_or_default();
                    let new_report = new
                        .field(b"report")
                        .filter(|f| f.shape == Shape::Block)
                        .and_then(|f| parse_report(&f.body).ok())
                        .unwrap_or_default();
                    if old_report != new_report && !new_report.is_empty() {
                        let sections: Vec<Vec<u8>> =
                            new_report.iter().map(|s| s.name.clone()).collect();
                        push(time.clone(), k, rt::ev_lane_report(&name, &sections));
                    }
                    if old.field(b"brief").map(|f| &f.body) != new.field(b"brief").map(|f| &f.body)
                    {
                        let goal = brief_goal(&record_brief(&new));
                        push(time.clone(), k, rt::ev_lane_delegated(&name, &goal));
                    }
                }
                _ => {}
            }
        }
    }
    events.sort_by(|a, b| {
        a.sort_time
            .cmp(&b.sort_time)
            .then_with(|| a.key.cmp(&b.key))
            .then_with(|| a.version.cmp(&b.version))
            .then_with(|| a.seq.cmp(&b.seq))
    });
    events
}

struct EventsBuilt {
    unit: Vec<u8>,
    events: Vec<EventLine>,
}

fn build_events(job: &RecordJob, data: &Data) -> Result<EventsBuilt, Decision> {
    let raw = job.operand(0).unwrap_or(b"");
    let unit = raw.strip_prefix(b"unit#").unwrap_or(raw);
    if unit.is_empty() || unit.contains(&b'/') || crate::contract::Unit::new(unit).is_err() {
        return Err(refuse(
            EVENTS,
            ERR_ENTITY_NOT_FOUND,
            rt::events_unit_missing(raw),
        ));
    }
    let unit_rec = load_unit(data, unit, EVENTS, EVENTS_ACT)?;
    if unit_rec.is_none() {
        return Err(refuse(
            EVENTS,
            ERR_ENTITY_NOT_FOUND,
            rt::events_unit_missing(unit),
        ));
    }
    let prefix = [unit, b"/"].concat();
    let child = load_prefix(data, &prefix, EVENTS, EVENTS_ACT)?;
    let mut records: Vec<(Vec<u8>, Record)> = Vec::new();
    if let Some(u) = unit_rec {
        records.push((u.unit, u.rec));
    }
    for (key, _, rec) in child {
        records.push((key, rec));
    }
    let traces = unit_traces(data, unit, EVENTS, EVENTS_ACT)?;
    let events = collect_events(unit, &records, &traces);
    Ok(EventsBuilt {
        unit: unit.to_vec(),
        events,
    })
}

/// Decide `ctx unit events`: fetch the unit's records and traces.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_events(job: &RecordJob, data: &Data) -> Decision {
    match build_events(job, data) {
        Ok(_) => Decision::Planned(Plan::read()),
        Err(d) => d,
    }
}

/// Answer `ctx unit events` after its read decision.
pub fn answer_events(
    job: &RecordJob,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let built = build_events(job, data).ok()?;
    let mut out = rt::events_head(&built.unit);
    for ev in &built.events {
        out.extend_from_slice(&rt::events_line(&ev.time, &ev.body));
    }
    Some(record_answer(EVENTS, out, Vec::new()))
}

// ---------------------------------------------------------------- search

#[derive(Clone, Debug)]
struct SearchSpec {
    query: Vec<u8>,
    unit: Option<Vec<u8>>,
    all: bool,
    etype: Vec<u8>,
    mode: Vec<u8>,
    limit: usize,
    json: bool,
}

fn parse_search(job: &RecordJob) -> Result<SearchSpec, Decision> {
    let mut unit: Option<Vec<u8>> = None;
    let mut all = false;
    let mut etype = Vec::new();
    let mut mode = b"exact".to_vec();
    let mut limit_raw = b"20".to_vec();
    let mut json = job.json;
    for flag in &job.flags {
        let name = flag.name.as_slice();
        match name {
            b"unit" => match &flag.value {
                Some(v) => unit = Some(v.clone()),
                None => {
                    return Err(refuse(
                        SEARCH,
                        ERR_INVALID_ARGUMENT,
                        rt::search_problem(rt::search_bare_value(b"unit")),
                    ))
                }
            },
            b"all" => all = true,
            b"type" => match &flag.value {
                Some(v) => etype = v.clone(),
                None => {
                    return Err(refuse(
                        SEARCH,
                        ERR_INVALID_ARGUMENT,
                        rt::search_problem(rt::search_bare_value(b"type")),
                    ))
                }
            },
            b"mode" => match &flag.value {
                Some(v) => mode = v.clone(),
                None => {
                    return Err(refuse(
                        SEARCH,
                        ERR_INVALID_ARGUMENT,
                        rt::search_problem(rt::search_bare_value(b"mode")),
                    ))
                }
            },
            b"limit" => match &flag.value {
                Some(v) => limit_raw = v.clone(),
                None => {
                    return Err(refuse(
                        SEARCH,
                        ERR_INVALID_ARGUMENT,
                        rt::search_problem(rt::search_bare_value(b"limit")),
                    ))
                }
            },
            b"json" => json = true,
            b"entity" => {
                return Err(refuse(
                    SEARCH,
                    ERR_INVALID_ARGUMENT,
                    rt::search_problem(rt::search_entity_retired()),
                ))
            }
            other => {
                return Err(refuse(
                    SEARCH,
                    ERR_INVALID_ARGUMENT,
                    rt::search_problem(rt::search_unknown_flag(other)),
                ))
            }
        }
    }
    let query = job.operand(0).unwrap_or(b"");
    if job.operand(1).is_some() {
        return Err(refuse(
            SEARCH,
            ERR_INVALID_ARGUMENT,
            rt::search_problem(rt::search_retired_unit()),
        ));
    }
    if query
        .iter()
        .all(|&c| matches!(c, b' ' | b'\t' | b'\r' | b'\n'))
    {
        return Err(refuse(
            SEARCH,
            ERR_INVALID_ARGUMENT,
            rt::search_query_empty(),
        ));
    }
    if all && unit.is_some() {
        return Err(refuse(
            SEARCH,
            ERR_INVALID_ARGUMENT,
            rt::search_all_and_unit(),
        ));
    }
    if mode != b"exact" {
        return Err(refuse(
            SEARCH,
            ERR_INVALID_ARGUMENT,
            rt::search_not_a_mode(&mode),
        ));
    }
    if limit_raw.is_empty()
        || !limit_raw.iter().all(u8::is_ascii_digit)
        || limit_raw.first() == Some(&b'0')
    {
        return Err(refuse(
            SEARCH,
            ERR_INVALID_ARGUMENT,
            rt::search_problem(rt::search_bad_limit(&limit_raw)),
        ));
    }
    let limit = std::str::from_utf8(&limit_raw)
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(20);
    let known = matches!(
        etype.as_slice(),
        b"" | b"all"
            | b"session"
            | b"task"
            | b"scope"
            | b"note"
            | b"wait"
            | b"finding"
            | b"entry"
            | b"lane"
            | b"lane_entry"
            | b"journal"
            | b"unit"
    );
    if !known {
        return Err(refuse(
            SEARCH,
            ERR_INVALID_ARGUMENT,
            rt::search_unknown_type(&etype),
        ));
    }
    Ok(SearchSpec {
        query: query.to_vec(),
        unit,
        all,
        etype,
        mode,
        limit,
        json,
    })
}

fn type_matches(etype: &[u8], kind: &[u8]) -> bool {
    if etype.is_empty() || etype == b"all" {
        return true;
    }
    match etype {
        b"task" => kind == b"scope",
        b"lane_entry" => kind == b"journal",
        _ => etype == kind,
    }
}

fn cmp_born_key(a: &Record, ak: &[u8], b: &Record, bk: &[u8]) -> std::cmp::Ordering {
    let ab = a.value(b"_born");
    let bb = b.value(b"_born");
    match (ab.is_empty(), bb.is_empty()) {
        (false, false) => ab.cmp(&bb).then_with(|| ak.cmp(bk)),
        (true, true) => ak.cmp(bk),
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
    }
}

fn search_priority(kind: &[u8]) -> u8 {
    match kind {
        b"note" => 0,
        b"finding" => 1,
        b"entry" => 2,
        b"scope" => 3,
        b"wait" => 4,
        b"lane" => 5,
        b"journal" => 6,
        _ => 7,
    }
}

fn note_search_label(
    rec: &Record,
    unit: &[u8],
    scopes: &[ScopeRec],
    unit_status: &[u8],
) -> Vec<u8> {
    let standing = rec.value(b"status");
    let left = rec.value(b"left_why");
    if standing == b"let_go" || standing == b"put_right" || standing == b"digested" {
        let reason = if left.is_empty() {
            standing.clone()
        } else {
            left
        };
        return rt::label_no_longer_stands(&reason);
    }
    let about = rec.values(b"about");
    if about.is_empty() {
        if unit_status == b"closed" {
            return rt::label_no_longer_stands(rt::LEFT_UNIT);
        }
        return rt::label_in_front().to_vec();
    }
    let mut all_left = true;
    let mut last_scope = Vec::new();
    for a in &about {
        let name = scope_label(a);
        last_scope = name.clone();
        let status = scopes
            .iter()
            .find(|s| s.name == name)
            .map(|s| s.rec.value(b"status"))
            .unwrap_or_default();
        if !matches!(status.as_slice(), b"concluded" | b"dropped") {
            all_left = false;
            break;
        }
    }
    if all_left && !last_scope.is_empty() {
        let mut reason = rt::LEFT_WITH_PREFIX.to_vec();
        reason.extend_from_slice(&last_scope);
        return rt::label_no_longer_stands(&reason);
    }
    let _ = unit;
    rt::label_in_front().to_vec()
}

fn search_label(
    kind: &[u8],
    rec: &Record,
    unit: &[u8],
    scopes: &[ScopeRec],
    unit_status: &[u8],
) -> Vec<u8> {
    match kind {
        b"note" => note_search_label(rec, unit, scopes, unit_status),
        b"finding" => {
            let status = rec.value(b"status");
            if status == b"withdrawn" {
                let why = rec.value(b"withdrawn_why");
                let reason = if why.is_empty() {
                    b"withdrawn".to_vec()
                } else {
                    why
                };
                rt::label_no_longer_stands(&reason)
            } else if status == b"replaced" {
                let succ = rec.value(b"successor");
                let mut reason = rt::REPLACED_BY_PREFIX.to_vec();
                reason.extend_from_slice(&succ);
                rt::label_no_longer_stands(&reason)
            } else {
                rt::label_stands().to_vec()
            }
        }
        b"entry" | b"journal" => {
            let standing = rec.value(b"status");
            let left = rec.value(b"left_why");
            if standing == b"digested" {
                if let Some(name) = left.strip_prefix(rt::DIGESTED_BY_FINDING_PREFIX) {
                    rt::label_old_entry_digested(name)
                } else if !left.is_empty() {
                    rt::label_old_entry_left(&left)
                } else {
                    rt::label_old_entry_in_front().to_vec()
                }
            } else if standing == b"left" {
                let reason = if left.is_empty() {
                    rt::LET_GO.to_vec()
                } else {
                    left
                };
                rt::label_no_longer_stands(&reason)
            } else if standing == b"in_front" || standing.is_empty() {
                rt::label_old_entry_in_front().to_vec()
            } else {
                rt::label_stands().to_vec()
            }
        }
        b"scope" => match rec.value(b"status").as_slice() {
            b"concluded" => rt::label_concluded().to_vec(),
            b"dropped" => rt::label_dropped().to_vec(),
            _ => rt::label_stands().to_vec(),
        },
        b"wait" => {
            if rec.value(b"status") == b"let_go" {
                let why = rec.value(b"why");
                let reason = if why.is_empty() {
                    rt::LET_GO.to_vec()
                } else {
                    why
                };
                rt::label_no_longer_stands(&reason)
            } else {
                rt::label_stands().to_vec()
            }
        }
        _ => rt::label_stands().to_vec(),
    }
}

fn search_lines(rec: &Record) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for f in &rec.fields {
        if mechanical(&f.name) {
            continue;
        }
        match f.shape {
            Shape::Line => {
                for v in &f.values {
                    for line in v.split(|&c| c == b'\n') {
                        out.push(line.to_vec());
                    }
                }
            }
            Shape::Block => {
                for line in f.body.split(|&c| c == b'\n') {
                    out.push(line.to_vec());
                }
            }
        }
    }
    out
}

struct SearchRow {
    unit: Vec<u8>,
    container: Vec<u8>,
    typ: Vec<u8>,
    id: Vec<u8>,
    address: Vec<u8>,
    snippet: Vec<u8>,
    read: Vec<u8>,
    label: Vec<u8>,
}

fn build_search_rows(
    spec: &SearchSpec,
    records: &[(Vec<u8>, Record)],
) -> Result<Vec<SearchRow>, Decision> {
    let mut unit_records: Vec<(&Vec<u8>, &Record)> = records
        .iter()
        .filter(|(k, _)| !k.contains(&b'/'))
        .map(|(k, r)| (k, r))
        .collect();
    unit_records.sort_by(|a, b| a.0.cmp(b.0));
    let scoped_units: Vec<Vec<u8>> = if let Some(u) = &spec.unit {
        if !unit_records
            .iter()
            .any(|(k, _)| k.as_slice() == u.as_slice())
        {
            return Err(refuse(
                SEARCH,
                ERR_ENTITY_NOT_FOUND,
                rt::search_unit_missing(u),
            ));
        }
        vec![u.clone()]
    } else if spec.all {
        unit_records.iter().map(|(k, _)| (*k).clone()).collect()
    } else {
        unit_records
            .iter()
            .filter(|(_, r)| r.value(b"status") == b"active")
            .map(|(k, _)| (*k).clone())
            .collect()
    };
    let matcher = ExactMatcher::new(&spec.query);
    let mut rows: Vec<SearchRow> = Vec::new();
    for unit in &scoped_units {
        let unit_rec = records
            .iter()
            .find(|(k, _)| k.as_slice() == unit.as_slice());
        let unit_status = unit_rec
            .map(|(_, r)| r.value(b"status"))
            .unwrap_or_default();
        let scope_prefix = [unit.as_slice(), b"/scope/"].concat();
        let scopes: Vec<ScopeRec> = records
            .iter()
            .filter_map(|(k, r)| {
                if k.starts_with(scope_prefix.as_slice()) {
                    Some(ScopeRec {
                        name: last_segment(k),
                        key: k.clone(),
                        bytes: Vec::new(),
                        rec: r.clone(),
                    })
                } else {
                    None
                }
            })
            .collect();
        let mut unit_rows: Vec<(&Vec<u8>, &Record, &'static [u8], u8)> = records
            .iter()
            .filter_map(|(k, r)| {
                let kind = container_of_key(unit, k)?;
                if kind == b"unit" {
                    return None;
                }
                if !type_matches(&spec.etype, kind) {
                    return None;
                }
                Some((k, r, kind, search_priority(kind)))
            })
            .collect();
        unit_rows.sort_by(|a, b| a.3.cmp(&b.3).then_with(|| cmp_born_key(a.1, a.0, b.1, b.0)));
        for (key, rec, kind, _) in unit_rows {
            let mut matched: Option<Vec<u8>> = None;
            for line in search_lines(rec) {
                if matcher.matches(&line) {
                    let sn = matcher.snippet(&line);
                    matched = Some(if sn.is_empty() {
                        line.trim_ascii().to_vec()
                    } else {
                        sn
                    });
                    break;
                }
            }
            let Some(snippet) = matched else { continue };
            let (_, id) = key_container_id(unit, key);
            let label = search_label(kind, rec, unit, &scopes, &unit_status);
            let read = rt::read_command(key);
            rows.push(SearchRow {
                unit: unit.clone(),
                container: key.clone(),
                typ: kind.to_vec(),
                id,
                address: record_address(key),
                snippet,
                read,
                label,
            });
        }
    }
    Ok(rows)
}

fn search_record_scope(spec: &SearchSpec) -> RecordScope<'_> {
    if let Some(unit) = spec.unit.as_deref() {
        RecordScope::One(unit)
    } else if spec.all {
        RecordScope::All
    } else {
        RecordScope::Active
    }
}

/// Decide `ctx unit search`: parse the flags, load the units in scope, and check the unit.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_search(job: &RecordJob, data: &Data) -> Decision {
    let spec = match parse_search(job) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let records = match load_scoped_records(data, search_record_scope(&spec), SEARCH, SEARCH_ACT) {
        Ok(r) => r,
        Err(d) => return d,
    };
    match build_search_rows(&spec, &records) {
        Ok(_) => Decision::Planned(Plan::read()),
        Err(d) => d,
    }
}

/// Answer `ctx unit search` after its read decision.
pub fn answer_search(
    job: &RecordJob,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let spec = parse_search(job).ok()?;
    let records = load_scoped_records(data, search_record_scope(&spec), SEARCH, SEARCH_ACT).ok()?;
    let rows = build_search_rows(&spec, &records).ok()?;
    let total = rows.len();
    let shown = &rows[..rows.len().min(spec.limit)];
    let mut out = Vec::new();
    if spec.json {
        let json_rows: Vec<rt::SearchJsonRow> = shown
            .iter()
            .map(|r| rt::SearchJsonRow {
                unit: r.unit.clone(),
                container: r.container.clone(),
                typ: r.typ.clone(),
                id: r.id.clone(),
                address: r.address.clone(),
                snippet: r.snippet.clone(),
                read: r.read.clone(),
                label: r.label.clone(),
            })
            .collect();
        out.extend_from_slice(&rt::search_json(&spec.query, &spec.mode, total, &json_rows));
        return Some(record_answer(SEARCH, out, Vec::new()));
    }
    let single = spec.unit.is_some() || total == 0;
    if single {
        let u = spec.unit.as_deref().unwrap_or(b"");
        if !u.is_empty() {
            out.extend_from_slice(&rt::search_head(u, &spec.query));
            for r in shown {
                out.extend_from_slice(&rt::search_row(&r.address, &r.label, &r.snippet));
            }
        }
    } else {
        let mut current: Option<Vec<u8>> = None;
        for r in shown {
            if current.as_deref() != Some(r.unit.as_slice()) {
                out.extend_from_slice(&rt::search_head(&r.unit, &spec.query));
                current = Some(r.unit.clone());
            }
            out.extend_from_slice(&rt::search_row(&r.address, &r.label, &r.snippet));
        }
    }
    Some(record_answer(SEARCH, out, Vec::new()))
}

// ---------------------------------------------------------------- check

const CONTAINERS: [&[u8]; 8] = [
    b"unit", b"scope", b"note", b"wait", b"finding", b"entry", b"lane", b"journal",
];

fn declared_container(name: &[u8]) -> bool {
    CONTAINERS.contains(&name)
}

fn decl_segments(name: &[u8]) -> Vec<&'static [u8]> {
    match name {
        b"unit" => vec![b"unit"],
        b"scope" => vec![b"unit", b"scope"],
        b"note" => vec![b"unit", b"note"],
        b"wait" => vec![b"unit", b"wait"],
        b"finding" => vec![b"unit", b"finding"],
        b"entry" => vec![b"unit", b"entry"],
        b"lane" => vec![b"unit", b"lane"],
        _ => vec![b"unit", b"lane", b"journal"],
    }
}

fn key_container(unit: &[u8], key: &[u8]) -> Option<&'static [u8]> {
    if key == unit {
        return Some(b"unit");
    }
    let uprefix = [unit, b"/"].concat();
    let rest = key.strip_prefix(uprefix.as_slice())?;
    let segs: Vec<&[u8]> = rest.split(|&c| c == b'/').collect();
    match segs.as_slice() {
        [b"scope", _] => Some(b"scope"),
        [b"note", _] => Some(b"note"),
        [b"wait", _] => Some(b"wait"),
        [b"finding", _] => Some(b"finding"),
        [b"entry", _] => Some(b"entry"),
        [b"lane", _] => Some(b"lane"),
        [b"lane", _, b"journal", _] => Some(b"journal"),
        _ => None,
    }
}

fn conformed_bytes(decl: &Decl, rec: &Record) -> Vec<u8> {
    let mut clean = rec.clone();
    clean.fields.retain(|f| {
        if mechanical(&f.name) {
            return false;
        }
        f.name != b"ref" || decl.declares_ref()
    });
    if decl.declares_ref() {
        if let Some(f) = clean.field_mut(b"ref") {
            if f.shape == Shape::Line {
                f.values = f.values.iter().take(1).cloned().collect();
            }
        }
    }
    clean.emit(&[])
}

struct CheckBuilt {
    unit: Vec<u8>,
    count: u64,
    breaks: Vec<(Vec<u8>, Vec<u8>, &'static [u8])>,
}

fn build_check(job: &RecordJob, data: &Data) -> Result<CheckBuilt, Decision> {
    let raw = job.operand(0).unwrap_or(b"");
    let unit = raw.strip_prefix(b"unit#").unwrap_or(raw);
    if unit.is_empty() || unit.contains(&b'/') || crate::contract::Unit::new(unit).is_err() {
        return Err(refuse(
            CHECK,
            ERR_ENTITY_NOT_FOUND,
            rt::check_unit_missing(raw),
        ));
    }
    let filter: Option<&[u8]> = match job.operand(1) {
        None => None,
        Some(c) => {
            if !declared_container(c) {
                return Err(refuse(
                    CHECK,
                    ERR_INVALID_ARGUMENT,
                    rt::check_container_not_declared(c, unit),
                ));
            }
            Some(c)
        }
    };
    let unit_rec = load_unit(data, unit, CHECK, CHECK_ACT)?;
    let Some(unit_rec) = unit_rec else {
        return Err(refuse(
            CHECK,
            ERR_ENTITY_NOT_FOUND,
            rt::check_unit_missing(unit),
        ));
    };
    let prefix = [unit, b"/"].concat();
    let child = load_prefix(data, &prefix, CHECK, CHECK_ACT)?;
    let mut records: Vec<(Vec<u8>, Record)> = vec![(unit_rec.unit, unit_rec.rec)];
    for (key, _, rec) in child {
        records.push((key, rec));
    }
    let mut decls: Vec<(&'static [u8], Decl)> = Vec::new();
    for name in CONTAINERS {
        if filter.is_none_or(|f| f == name) {
            let d = need_decl(data, b"unit", &decl_segments(name), CHECK, CHECK_ACT)?;
            decls.push((name, d));
        }
    }
    let mut count = 0u64;
    let mut breaks = Vec::new();
    let mut scopes: Vec<ScopeRec> = Vec::new();
    let scope_prefix = [unit, b"/scope/"].concat();
    for (key, rec) in &records {
        if let Some(name) = key.strip_prefix(scope_prefix.as_slice()) {
            if !name.contains(&b'/') {
                scopes.push(ScopeRec {
                    name: name.to_vec(),
                    key: key.clone(),
                    bytes: Vec::new(),
                    rec: rec.clone(),
                });
            }
        }
    }
    for (key, rec) in &records {
        let Some(container) = key_container(unit, key) else {
            continue;
        };
        if let Some(f) = filter {
            if f != container {
                continue;
            }
        }
        let Some((_, decl)) = decls.iter().find(|(n, _)| *n == container) else {
            continue;
        };
        count += 1;
        let clean = conformed_bytes(decl, rec);
        let violations = match store_text::conforms(decl, &clean) {
            Ok(v) => v,
            Err(_) => {
                return Err(refuse(
                    CHECK,
                    ERR_SCHEMA_VIOLATION,
                    unit_text::record_malformed(CHECK_ACT),
                ))
            }
        };
        let mut rules: Vec<Vec<u8>> = Vec::new();
        if let Some(v) = violations.first() {
            rules.push(rt::violation_phrase(v));
        }
        if container == b"scope" {
            let name = last_segment(key);
            if crate::unit_records::ring_anchor_scope(&name, &scopes).as_deref()
                == Some(name.as_slice())
            {
                if let Some(cycle) = crate::unit_records::scope_ring_cycle(&name, &scopes) {
                    rules.push(rt::check_ring_rule(b"part_of", &cycle));
                }
            }
        } else if container == b"unit" {
            if let Some(sname) = crate::unit_records::own_scope_name(&rec.value(b"part_of"), unit) {
                let chain = crate::unit_records::chain_display(unit, &sname, &scopes);
                rules.push(rt::check_ring_rule(b"part_of", &chain));
            }
            if rec
                .values(b"ref_units")
                .iter()
                .any(|v| v.as_slice() == crate::unit_records::unit_address(unit).as_slice())
            {
                rules.push(rt::check_ref_units_ring_rule(unit));
            }
        }
        for rule in rules {
            breaks.push((record_address(key), rule, container));
        }
    }
    Ok(CheckBuilt {
        unit: unit.to_vec(),
        count,
        breaks,
    })
}

/// Decide `ctx unit check`: check the unit's records against their declarations.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_check(job: &RecordJob, data: &Data) -> Decision {
    match build_check(job, data) {
        Ok(_) => Decision::Planned(Plan::read()),
        Err(d) => d,
    }
}

/// Answer `ctx unit check` after its read decision: the clean answer line.
pub fn answer_check(
    job: &RecordJob,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let built = build_check(job, data).ok()?;
    if !built.breaks.is_empty() {
        let mut err = rt::check_breaks_head(&built.unit, built.breaks.len() as u64);
        for (addr, rule, container) in &built.breaks {
            err.extend_from_slice(&rt::check_break_line(addr, rule, container));
        }
        return Some(record_answer(CHECK, Vec::new(), err));
    }
    Some(record_answer(
        CHECK,
        rt::check_clean(&built.unit, built.count),
        Vec::new(),
    ))
}
