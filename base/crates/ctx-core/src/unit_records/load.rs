//! The record-based load: `ctx unit load` over the unit namespace's records, its sections in
//! order, its block paging, the lane load, the JSON data form, the old-entry footer, the rhythm
//! line, and the pure derived arrival rule. The answer is the tagged load view for the app to
//! page with `ctx_core::load::paginate`, or the compact JSON object with `--json`; hooks, banners,
//! and the refs form stay the app's.

use std::cmp::Ordering;

use crate::contract::{
    Answer, Data, Decision, Function, Lacked, Landing, Plan, Refusal, RhythmInForce,
    ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
};
use crate::job::RecordJob;
use crate::load::paginate;
use crate::rhythm_records::{current_line, current_line_from_steps};
use crate::store_text::{Record, Shape};
use crate::text::{jbool, jstr};
use crate::unit_records::{
    brief_report_sections, load_prefix, load_scopes, load_unit, need_value, parse_brief,
    parse_plan, parse_stamp, parsed, record_answer, record_name, refuse_text, scope_address,
    unit_address, KeyedRecord, ScopeRec,
};
use crate::wire::load_text as lt;

/// The function and act name the load's refusals and malformed-record lines carry.
const ACT_LOAD: &[u8] = lt::ACT_LOAD;

/// One block of the load view: a unique tag (its top-level section plus `#<block>` when a
/// section holds several blocks) and the printed lines of the block.
struct Block {
    tag: Vec<u8>,
    lines: Vec<Vec<u8>>,
}

impl Block {
    fn new(tag: Vec<u8>, lines: Vec<Vec<u8>>) -> Block {
        Block { tag, lines }
    }
}

/// A unique block tag under a top-level section: the first block of the section carries the bare
/// section key, later blocks append `#<suffix>` so `paginate` starts a block at each one.
fn block_tag(base: &[u8], suffix: Option<&[u8]>) -> Vec<u8> {
    let mut out = base.to_vec();
    if let Some(s) = suffix {
        out.push(b'#');
        out.extend_from_slice(s);
    }
    out
}

/// The top-level section key of a block tag: the bytes before the first `#`.
pub fn section_key(tag: &[u8]) -> &[u8] {
    match tag.iter().position(|&c| c == b'#') {
        Some(at) => &tag[..at],
        None => tag,
    }
}

/// The kept refs form's tagged view: for each named unit in order its read-only heading, notice
/// lines, and the unit's own record load lines re-tagged under its `ref <unit>` section. Pure
/// and read-only, with no hook of its own.
pub fn refs_tagged(units: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut push = |unit: &[u8], line: &[u8]| {
        out.extend_from_slice(b"ref ");
        out.extend_from_slice(unit);
        out.push(b'\t');
        out.extend_from_slice(line);
        out.push(b'\n');
    };
    for (unit, tagged) in units {
        push(unit, &lt::ref_unit_head(unit));
        for line in lt::ref_unit_notice() {
            push(unit, &line);
        }
        for raw in tagged.split(|&c| c == b'\n') {
            if raw.is_empty() {
                continue;
            }
            let text = match raw.iter().position(|&c| c == b'\t') {
                Some(at) => &raw[at + 1..],
                None => raw,
            };
            push(unit, text);
        }
    }
    out
}

/// Join the blocks into the tagged view `paginate` reads: each line as `<tag>\t<text>`, ended by
/// a newline.
fn tagged_view(blocks: &[Block]) -> Vec<u8> {
    let mut out = Vec::new();
    for b in blocks {
        for line in &b.lines {
            out.extend_from_slice(&b.tag);
            out.push(b'\t');
            out.extend_from_slice(line);
            out.push(b'\n');
        }
    }
    out
}

fn rec_refs(rec: &Record) -> Vec<Vec<u8>> {
    rec.values(b"ref")
}

/// Order two records for the load: by their `_born` time when known, unknown birth before known,
/// and by key on a tie or when neither birth is known.
fn cmp_order(ra: &Record, ka: &[u8], rb: &Record, kb: &[u8]) -> Ordering {
    let ba = ra.value(b"_born");
    let bb = rb.value(b"_born");
    match (ba.is_empty(), bb.is_empty()) {
        (false, false) => ba.cmp(&bb).then_with(|| ka.cmp(kb)),
        (true, true) => ka.cmp(kb),
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
    }
}

fn sort_scopes(scopes: &mut [ScopeRec]) {
    scopes.sort_by(|a, b| cmp_order(&a.rec, &a.key, &b.rec, &b.key));
}

fn sort_keyed(rows: &mut [KeyedRecord]) {
    rows.sort_by(|a, b| cmp_order(&a.2, &a.0, &b.2, &b.0));
}

fn last_segment(key: &[u8]) -> Vec<u8> {
    key.rsplit(|&c| c == b'/').next().unwrap_or(key).to_vec()
}

fn after_scope_slash(value: &[u8]) -> Option<Vec<u8>> {
    let pos = value.windows(7).position(|w| w == b"/scope/")?;
    Some(value[pos + 7..].to_vec())
}

fn after_lane_slash(value: &[u8]) -> Option<Vec<u8>> {
    let pos = value.windows(6).position(|w| w == b"/lane/")?;
    Some(value[pos + 6..].to_vec())
}

fn parse_part_of(part_of: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let rest = part_of.strip_prefix(b"unit#")?;
    let scope = after_scope_slash(rest)?;
    if scope.is_empty() || scope.contains(&b'/') {
        return None;
    }
    let at = rest.windows(7).position(|w| w == b"/scope/")?;
    Some((rest[..at].to_vec(), scope))
}

/// The parent label printed in a scope line's `(part of ...)`.
fn part_label(part_of: &[u8], unit: &[u8], scopes: &[ScopeRec]) -> Vec<u8> {
    if part_of == unit_address(unit).as_slice() || part_of == unit {
        return lt::part_unit();
    }
    if part_of.is_empty() || part_of == b"none" {
        return lt::part_nothing();
    }
    if let Some(name) = after_scope_slash(part_of) {
        if scopes.iter().any(|s| s.name == name) || !name.is_empty() {
            return name;
        }
    }
    part_of.to_vec()
}

/// The stored plan lines of one scope record: the plan block parsed, empty when absent or
/// unreadable.
fn scope_plan(rec: &Record) -> Vec<crate::unit_records::PlanLine> {
    rec.field(b"plan")
        .filter(|f| f.shape == Shape::Block)
        .map(|f| parse_plan(&f.body).unwrap_or_default())
        .unwrap_or_default()
}

/// The count of notes in front about one waiting scope: notes of the notes container whose
/// status is `in_front` and whose `about` names the scope by address or bare name; old entries
/// never count.
pub(crate) fn scope_note_count(unit: &[u8], scope: &ScopeRec, notes: &[KeyedRecord]) -> u64 {
    let address = scope_address(unit, &scope.name);
    notes
        .iter()
        .filter(|(_, _, rec)| {
            rec.value(b"status") == b"in_front" && about_has_scope(rec, &address, &scope.name)
        })
        .count() as u64
}

/// The waiting scope's text after its name and parent: its objective, then the first unticked
/// plan line marked as next, then the count of notes in front about it.
pub(crate) fn waiting_scope_text(rec: &Record, notes: u64) -> Vec<u8> {
    let plan = scope_plan(rec);
    let next = plan.iter().find(|l| !l.ticked).map(|l| l.text.as_slice());
    lt::waiting_line_text(&rec.value(b"objective"), next, notes)
}

/// Whether a record's `about` list names a scope by its address or its bare name.
fn about_has_scope(rec: &Record, address: &[u8], name: &[u8]) -> bool {
    rec.values(b"about")
        .iter()
        .any(|a| a == address || a == name)
}

/// The list of a record's `about` values, with the literal `none` treated as no scope.
fn about_values(rec: &Record) -> Vec<Vec<u8>> {
    rec.values(b"about")
        .into_iter()
        .filter(|a| a != b"none")
        .collect()
}

fn about_label(about: &[Vec<u8>]) -> Vec<u8> {
    if about.is_empty() {
        return lt::about_no_scope();
    }
    let labels: Vec<Vec<u8>> = about
        .iter()
        .map(|a| after_scope_slash(a).unwrap_or_else(|| last_segment(a)))
        .collect();
    lt::joined(&labels)
}

/// The on-phrase of an open wait line: from the child when the wait carries one (`on lane <lane>`
/// or `on unit <unit>`), else the stored `on` value as `on <word>`.
fn open_wait_on_phrase(rec: &Record) -> Vec<u8> {
    let child = rec.value(b"child");
    if !child.is_empty() {
        if let Some(lane) = after_lane_slash(&child) {
            return lt::on_lane(&last_segment(&lane));
        }
        if let Some(name) = child.strip_prefix(b"unit#") {
            return lt::on_unit(name);
        }
    }
    let mut out = b"on ".to_vec();
    out.extend_from_slice(&rec.value(b"on"));
    out
}

fn open_wait_line_for(key: &[u8], rec: &Record) -> Vec<u8> {
    let about = about_label(&about_values(rec));
    lt::open_wait_line(
        &last_segment(key),
        &open_wait_on_phrase(rec),
        &rec.value(b"for"),
        &about,
    )
}

fn format_time(changed: &[u8]) -> Vec<u8> {
    if changed.len() < 16 {
        return changed.to_vec();
    }
    let mut out = changed[..16].to_vec();
    if out.get(10) == Some(&b'T') {
        if let Some(pos) = out.get_mut(10) {
            *pos = b' ';
        }
    }
    out.extend_from_slice(b" UTC");
    out
}

/// Whether a record changed strictly after an arrival time.
fn acted_after(changed: &[u8], arrival: &[u8]) -> bool {
    !changed.is_empty() && !arrival.is_empty() && changed > arrival
}

/// One arrived wait shown as new at the owner's load until the owner acts in the scope it is
/// about (or the unit when about no scope).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrival {
    pub wait_id: Vec<u8>,
    pub about: Vec<Vec<u8>>,
    pub about_label: Vec<u8>,
    pub kind: Vec<u8>,
    pub on_phrase: Vec<u8>,
    pub time: Vec<u8>,
    pub what: Vec<u8>,
    pub read_at: Vec<u8>,
}

/// The pure arrival rule: an arrived wait shows while no act has landed in the scope it is about
/// after the arrival (the wait's `_changed`); about no scope it shows while the unit record's
/// `_changed` is not newer; about several scopes it shows until every one of them has a newer
/// `_changed`. A wait about a scope does not turn that scope in hand: the load only reads.
pub fn arrivals(
    unit: &[u8],
    unit_rec: &Record,
    scopes: &[ScopeRec],
    waits: &[KeyedRecord],
) -> Vec<Arrival> {
    let mut out = Vec::new();
    for (key, _bytes, rec) in waits {
        if rec.value(b"status") != b"arrived" {
            continue;
        }
        // What the owner records itself by wait arrived carries no child; only an arrival from
        // outside (a lane's return or another unit's handback) is shown as new.
        if rec.value(b"child").is_empty() {
            continue;
        }
        let changed = rec.value(b"_changed");
        let about = about_values(rec);
        let visible = if about.is_empty() {
            !acted_after(&unit_rec.value(b"_changed"), &changed)
        } else {
            let mut all_newer = true;
            for a in &about {
                let scope = scopes
                    .iter()
                    .find(|s| scope_address(unit, &s.name) == *a || s.name == *a);
                let newer = match scope {
                    Some(s) => acted_after(&s.rec.value(b"_changed"), &changed),
                    None => false,
                };
                if !newer {
                    all_newer = false;
                    break;
                }
            }
            !all_newer
        };
        if !visible {
            continue;
        }
        let id = last_segment(key);
        let on = rec.value(b"on");
        let child = rec.value(b"child");
        let (kind, on_phrase) = if !child.is_empty() {
            if let Some(lane) = after_lane_slash(&child) {
                (lt::kind_lane_return(), lt::on_lane(&last_segment(&lane)))
            } else if let Some(name) = child.strip_prefix(b"unit#") {
                (lt::kind_handback(), lt::on_unit(name))
            } else {
                (lt::kind_arrival(), lt::on_named(&on))
            }
        } else {
            (lt::kind_arrival(), lt::on_named(&on))
        };
        let read_at = {
            let r = rec.value(b"read_at");
            if !r.is_empty() {
                r
            } else if !child.is_empty() {
                child
            } else {
                let mut addr = b"unit#".to_vec();
                addr.extend_from_slice(key);
                addr
            }
        };
        out.push(Arrival {
            wait_id: id,
            about_label: about_label(&about),
            about,
            kind,
            on_phrase,
            time: format_time(&changed),
            what: crate::wire::wait_arrived_display(&rec.value(b"what"), &rec.value(b"finding")),
            read_at,
        });
    }
    out
}

/// The rhythm line of the load: the one line `ctx rhythm current` prints from the unit's
/// `rhythm_stamp` field and the copy in effect. No stamp reads the none line; a stamp asks the
/// loop for the named rhythm's steps and reads the same in-force, completed, or stale line
/// `current_line` prints over the stamp and those steps.
fn rhythm_line_for(data: &Data, unit: &[u8], unit_rec: &Record) -> Result<Vec<u8>, Decision> {
    let stamp = unit_rec
        .field(b"rhythm_stamp")
        .filter(|f| f.shape == Shape::Block)
        .and_then(|f| parse_stamp(&f.body).ok());
    let Some(st) = stamp else {
        return Ok(current_line(unit, None, None));
    };
    match data.rhythm_in_force(Some(&st.name)) {
        None => Err(Decision::Lacked(Lacked::RhythmInForce {
            name: Some(st.name.clone()),
        })),
        Some(Err(f)) => Err(Decision::refused(Refusal::unreadable(
            Function::RecordLoad,
            f.call,
            f.failed.clone(),
        ))),
        Some(Ok(RhythmInForce::Steps { steps, .. })) => Ok(current_line_from_steps(
            unit,
            Some(&st),
            Some(steps.as_slice()),
        )),
        Some(Ok(_)) => Ok(current_line(unit, Some(&st), None)),
    }
}

struct MasterData {
    master: Vec<u8>,
    scope: Vec<u8>,
    scopes: Vec<ScopeRec>,
    notes: Vec<KeyedRecord>,
    findings: Vec<KeyedRecord>,
}

struct RefUnit {
    unit: Vec<u8>,
    scopes: Vec<ScopeRec>,
    notes: Vec<KeyedRecord>,
    findings: Vec<KeyedRecord>,
}

fn load_master(
    data: &Data,
    unit: &[u8],
    unit_rec: &Record,
    function: Function,
) -> Result<Option<MasterData>, Decision> {
    let part_of = unit_rec.value(b"part_of");
    let Some((master, scope)) = parse_part_of(&part_of) else {
        return Ok(None);
    };
    if master == unit {
        return Ok(None);
    }
    let Some(_master_bytes) = need_value(data, &master, function)? else {
        return Ok(None);
    };
    let mut mscopes = load_scopes(data, &master, function, ACT_LOAD)?;
    sort_scopes(&mut mscopes);
    let mut mnotes = load_prefix(
        data,
        &record_name(&[&master, b"note", b""]),
        function,
        ACT_LOAD,
    )?;
    sort_keyed(&mut mnotes);
    let mut mfindings = load_prefix(
        data,
        &record_name(&[&master, b"finding", b""]),
        function,
        ACT_LOAD,
    )?;
    sort_keyed(&mut mfindings);
    Ok(Some(MasterData {
        master,
        scope,
        scopes: mscopes,
        notes: mnotes,
        findings: mfindings,
    }))
}

/// Load every referenced unit named by `ref_units` other than this unit itself, each with its
/// scopes and findings, in the field's order and once each.
fn load_ref_units(
    data: &Data,
    unit: &[u8],
    unit_rec: &Record,
    function: Function,
) -> Result<Vec<RefUnit>, Decision> {
    let mut out: Vec<RefUnit> = Vec::new();
    for value in unit_rec.values(b"ref_units") {
        let name = value.strip_prefix(b"unit#").unwrap_or(&value);
        if name.is_empty()
            || name.contains(&b'/')
            || name == unit
            || out.iter().any(|r| r.unit == name)
        {
            continue;
        }
        let Some(_bytes) = need_value(data, name, function)? else {
            continue;
        };
        let mut scopes = load_scopes(data, name, function, ACT_LOAD)?;
        sort_scopes(&mut scopes);
        let mut notes = load_prefix(
            data,
            &record_name(&[name, b"note", b""]),
            function,
            ACT_LOAD,
        )?;
        sort_keyed(&mut notes);
        let mut findings = load_prefix(
            data,
            &record_name(&[name, b"finding", b""]),
            function,
            ACT_LOAD,
        )?;
        sort_keyed(&mut findings);
        out.push(RefUnit {
            unit: name.to_vec(),
            scopes,
            notes,
            findings,
        });
    }
    Ok(out)
}

fn scope_block_lines(
    unit: &[u8],
    scope: &ScopeRec,
    scopes: &[ScopeRec],
    notes: &[KeyedRecord],
) -> Vec<Vec<u8>> {
    let mut lines = Vec::new();
    let part = part_label(&scope.rec.value(b"part_of"), unit, scopes);
    lines.push(lt::scope_head(
        &scope.name,
        &part,
        &scope.rec.value(b"objective"),
    ));
    let criteria = scope.rec.value(b"criteria");
    if !criteria.is_empty() {
        lines.push(lt::criteria_line(&criteria));
    }
    let description = scope.rec.value(b"description");
    if !description.is_empty() {
        lines.push(lt::description_line(&description));
    }
    let details = scope.rec.value(b"details");
    if !details.is_empty() {
        lines.push(lt::details_line(&details));
    }
    let plan = scope_plan(&scope.rec);
    if !plan.is_empty() {
        lines.push(lt::plan_header());
        for (i, item) in plan.iter().enumerate() {
            lines.push(lt::plan_item((i + 1) as u64, item.ticked, &item.text));
        }
    }
    let address = scope_address(unit, &scope.name);
    for (nkey, _nbytes, nrec) in notes {
        if nrec.value(b"status") == b"in_front" && about_has_scope(nrec, &address, &scope.name) {
            lines.push(lt::note_line(&last_segment(nkey), &nrec.value(b"text")));
        }
    }
    let refs = rec_refs(&scope.rec);
    if !refs.is_empty() {
        lines.push(lt::refs_line(&refs));
    }
    lines
}

pub(crate) fn finding_lines(name: &[u8], rec: &Record) -> Vec<Vec<u8>> {
    let mut lines = vec![lt::finding_head(name, &rec.value(b"statement"))];
    match rec.value(b"status").as_slice() {
        b"withdrawn" => lines.push(lt::finding_status_withdrawn(&rec.value(b"withdrawn_why"))),
        b"replaced" => lines.push(lt::finding_status_replaced(&rec.value(b"successor"))),
        _ => lines.push(lt::finding_status_stands()),
    }
    let reason = rec.value(b"reason");
    if !reason.is_empty() {
        lines.push(lt::finding_why_line(&reason));
    }
    let ruled_out = rec.value(b"ruled_out");
    if !ruled_out.is_empty() {
        lines.push(lt::finding_ruled_out_line(&ruled_out));
    }
    let settled = rec.value(b"settled_in");
    let settled_display = if settled.is_empty() {
        lt::settled_no_scope()
    } else if let Some(scope) = after_scope_slash(&settled) {
        scope
    } else {
        settled
    };
    lines.push(lt::finding_settled_in_line(&settled_display));
    let said_by = rec.value(b"said_by");
    if !said_by.is_empty() {
        lines.push(lt::finding_said_by_line(&said_by));
    }
    let refs = rec_refs(rec);
    if !refs.is_empty() {
        lines.push(lt::refs_line(&refs));
    }
    if !rec.value(b"details").is_empty() {
        lines.push(lt::finding_details_mark());
    }
    lines
}

fn finding_stands(rec: &Record) -> bool {
    !matches!(rec.value(b"status").as_slice(), b"replaced" | b"withdrawn")
}

fn live_findings(findings: &[KeyedRecord]) -> Vec<(Vec<u8>, &Record)> {
    findings
        .iter()
        .filter(|(_, _, rec)| finding_stands(rec))
        .map(|(key, _, rec)| (last_segment(key), rec))
        .collect()
}

fn push_findings(blocks: &mut Vec<Block>, findings: &[KeyedRecord]) {
    let live = live_findings(findings);
    if live.is_empty() {
        blocks.push(Block::new(
            block_tag(b"findings", None),
            vec![lt::sec_findings(), lt::none_line()],
        ));
        return;
    }
    for (i, (name, rec)) in live.iter().enumerate() {
        let mut lines = finding_lines(name, rec);
        let tag = if i == 0 {
            lines.insert(0, lt::sec_findings());
            block_tag(b"findings", None)
        } else {
            block_tag(b"findings", Some(name))
        };
        blocks.push(Block::new(tag, lines));
    }
}

#[derive(Clone, Copy)]
struct UnitView<'a> {
    unit: &'a [u8],
    unit_rec: &'a Record,
    scopes: &'a [ScopeRec],
    notes: &'a [KeyedRecord],
    waits: &'a [KeyedRecord],
    findings: &'a [KeyedRecord],
    entries: &'a [KeyedRecord],
    master: Option<&'a MasterData>,
    refs: &'a [RefUnit],
    rhythm: &'a [u8],
}

fn build_unit_blocks(view: &UnitView<'_>) -> Vec<Block> {
    let UnitView {
        unit,
        unit_rec,
        scopes,
        notes,
        waits,
        findings,
        entries,
        master,
        refs,
        rhythm,
    } = *view;
    let mut blocks = Vec::new();
    let objective = unit_rec.value(b"objective");
    let status = unit_rec.value(b"status");
    let part_of_value = unit_rec.value(b"part_of");
    let status_part = if part_of_value.is_empty() || part_of_value == b"none" {
        lt::part_nothing()
    } else {
        part_of_value
    };
    let next = crate::units::next_line_text(unit, scopes);
    blocks.push(Block::new(
        block_tag(b"state", None),
        vec![
            lt::unit_head(unit, &objective),
            lt::unit_status(&status, &status_part),
            next,
        ],
    ));

    let arrived = arrivals(unit, unit_rec, scopes, waits);
    if !arrived.is_empty() {
        for (i, a) in arrived.iter().enumerate() {
            let mut lines = vec![
                lt::arrival_line(
                    &a.about_label,
                    &a.kind,
                    &a.wait_id,
                    &a.on_phrase,
                    &a.time,
                    &a.what,
                ),
                lt::arrival_read_at(&a.read_at),
            ];
            let tag = if i == 0 {
                lines.insert(0, lt::sec_new_from_outside());
                block_tag(b"new", None)
            } else {
                block_tag(b"new", Some(&a.wait_id))
            };
            blocks.push(Block::new(tag, lines));
        }
    }

    let mut part_groups: Vec<(Vec<u8>, Vec<Vec<u8>>)> = Vec::new();
    if let Some(m) = master {
        let mut lines = Vec::new();
        for s in &m.scopes {
            let mut addr = b"unit#".to_vec();
            addr.extend_from_slice(&record_name(&[&m.master, b"scope", &s.name]));
            let text = if s.rec.value(b"status") == b"waiting" {
                waiting_scope_text(&s.rec, scope_note_count(&m.master, s, &m.notes))
            } else {
                s.rec.value(b"objective")
            };
            lines.push(lt::part_of_scope_line(&addr, &text));
        }
        for (key, _, rec) in &m.findings {
            if !finding_stands(rec) {
                continue;
            }
            let mut addr = b"unit#".to_vec();
            addr.extend_from_slice(key);
            let mut statement = rec.value(b"statement");
            if !rec.value(b"details").is_empty() {
                statement.extend_from_slice(&lt::finding_details_ride_mark());
            }
            lines.push(lt::part_of_finding_line(&addr, &statement));
        }
        part_groups.push((lt::sec_part_of(&m.master, &m.scope), lines));
    }
    for r in refs {
        let mut lines = Vec::new();
        for s in &r.scopes {
            let mut addr = b"unit#".to_vec();
            addr.extend_from_slice(&record_name(&[&r.unit, b"scope", &s.name]));
            let text = if s.rec.value(b"status") == b"waiting" {
                waiting_scope_text(&s.rec, scope_note_count(&r.unit, s, &r.notes))
            } else {
                s.rec.value(b"objective")
            };
            lines.push(lt::part_of_scope_line(&addr, &text));
        }
        for (key, _, rec) in &r.findings {
            if !finding_stands(rec) {
                continue;
            }
            let mut addr = b"unit#".to_vec();
            addr.extend_from_slice(key);
            let mut statement = rec.value(b"statement");
            if !rec.value(b"details").is_empty() {
                statement.extend_from_slice(&lt::finding_details_ride_mark());
            }
            lines.push(lt::part_of_finding_line(&addr, &statement));
        }
        part_groups.push((lt::sec_ref_unit(&r.unit), lines));
    }
    let mut part_index = 0usize;
    for (header, lines) in part_groups {
        if lines.is_empty() {
            let suffix = (part_index > 0).then(|| part_index.to_string().into_bytes());
            let tag = block_tag(b"part", suffix.as_deref());
            blocks.push(Block::new(tag, vec![header]));
            part_index += 1;
            continue;
        }
        for (j, line) in lines.into_iter().enumerate() {
            let suffix = (part_index > 0).then(|| part_index.to_string().into_bytes());
            let tag = block_tag(b"part", suffix.as_deref());
            let mut blines = Vec::new();
            if j == 0 {
                blines.push(header.clone());
            }
            blines.push(line);
            blocks.push(Block::new(tag, blines));
            part_index += 1;
        }
    }

    let in_hand_scopes: Vec<&ScopeRec> = scopes
        .iter()
        .filter(|s| s.rec.value(b"status") == b"in_hand")
        .collect();
    for (i, scope) in in_hand_scopes.iter().enumerate() {
        let mut lines = scope_block_lines(unit, scope, scopes, notes);
        let tag = if i == 0 {
            lines.insert(0, lt::sec_in_hand());
            block_tag(b"in_hand", None)
        } else {
            block_tag(b"in_hand", Some(&scope.name))
        };
        blocks.push(Block::new(tag, lines));
    }

    let waiting: Vec<&ScopeRec> = scopes
        .iter()
        .filter(|s| s.rec.value(b"status") == b"waiting")
        .collect();
    for (i, scope) in waiting.iter().enumerate() {
        let part = part_label(&scope.rec.value(b"part_of"), unit, scopes);
        let text = waiting_scope_text(&scope.rec, scope_note_count(unit, scope, notes));
        let mut lines = vec![lt::scope_head(&scope.name, &part, &text)];
        let tag = if i == 0 {
            lines.insert(0, lt::sec_waiting());
            block_tag(b"waiting", None)
        } else {
            block_tag(b"waiting", Some(&scope.name))
        };
        blocks.push(Block::new(tag, lines));
    }

    let open_waits: Vec<&KeyedRecord> = waits
        .iter()
        .filter(|(_, _, rec)| rec.value(b"status") == b"open")
        .collect();
    if !open_waits.is_empty() {
        let mut sections: Vec<(Vec<u8>, Vec<Vec<u8>>)> = Vec::new();
        for (wkey, _, wrec) in &open_waits {
            let line = open_wait_line_for(wkey, wrec);
            sections.push((last_segment(wkey), vec![line]));
        }
        for (i, (id, mut lines)) in sections.into_iter().enumerate() {
            let tag = if i == 0 {
                lines.insert(0, lt::sec_open_waits());
                block_tag(b"waits", None)
            } else {
                block_tag(b"waits", Some(&id))
            };
            blocks.push(Block::new(tag, lines));
        }
    }

    if unit_rec.value(b"status") != b"closed" {
        let no_scope_notes: Vec<&KeyedRecord> = notes
            .iter()
            .filter(|(_, _, rec)| {
                rec.value(b"status") == b"in_front" && about_values(rec).is_empty()
            })
            .collect();
        for (i, (nkey, _, nrec)) in no_scope_notes.iter().enumerate() {
            let mut lines = vec![lt::no_scope_note_line(
                &last_segment(nkey),
                &nrec.value(b"text"),
            )];
            let tag = if i == 0 {
                lines.insert(0, lt::sec_about_no_scope());
                block_tag(b"no_scope", None)
            } else {
                block_tag(b"no_scope", Some(&last_segment(nkey)))
            };
            blocks.push(Block::new(tag, lines));
        }
    }

    push_findings(&mut blocks, findings);

    let concluded: Vec<&ScopeRec> = scopes
        .iter()
        .filter(|s| matches!(s.rec.value(b"status").as_slice(), b"concluded" | b"dropped"))
        .collect();
    for (i, scope) in concluded.iter().enumerate() {
        let status = scope.rec.value(b"status");
        let line = if status == b"dropped" {
            lt::dropped_line(&scope.name, &scope.rec.value(b"dropped_why"))
        } else {
            lt::concluded_line(&scope.name, &scope.rec.value(b"outcome"))
        };
        let mut lines = vec![line];
        let tag = if i == 0 {
            lines.insert(0, lt::sec_concluded());
            block_tag(b"concluded", None)
        } else {
            block_tag(b"concluded", Some(&scope.name))
        };
        blocks.push(Block::new(tag, lines));
    }

    let old: Vec<&KeyedRecord> = entries
        .iter()
        .filter(|(_, _, rec)| rec.value(b"status") == b"in_front")
        .collect();
    if !old.is_empty() {
        let count = old.len() as u64;
        let first_key = old.first().map(|e| e.0.clone()).unwrap_or_default();
        let mut first_addr = b"unit#".to_vec();
        first_addr.extend_from_slice(&first_key);
        let footer = lt::old_entry_footer(count, &first_addr);
        let last_index = old.len().saturating_sub(1);
        for (i, (key, _, rec)) in old.iter().enumerate() {
            let slug = last_segment(key);
            let group = rec.value(b"group");
            let what = rec.value(b"what");
            let line = if group.is_empty() {
                lt::old_entry_plain(&slug, &what)
            } else {
                lt::old_entry_grouped(&slug, &group, &what)
            };
            let tag = if i == 0 {
                block_tag(b"old", None)
            } else {
                block_tag(b"old", Some(&slug))
            };
            let mut lines = Vec::new();
            if i == 0 {
                lines.push(lt::sec_old_entries());
            }
            lines.push(line);
            if i == last_index {
                lines.push(footer.clone());
            }
            blocks.push(Block::new(tag, lines));
        }
    }

    blocks.push(Block::new(
        block_tag(b"rhythm", None),
        vec![lt::rhythm_line(rhythm)],
    ));
    blocks
}

fn brief_goal(lines: &[crate::unit_records::BriefLine]) -> Vec<u8> {
    lines
        .iter()
        .find(|l| l.key == b"goal")
        .map(|l| l.value.clone())
        .unwrap_or_default()
}

#[expect(
    clippy::too_many_arguments,
    reason = "the lane load threads the lane record and the unit records it reads directly"
)]
fn build_lane_blocks(
    unit: &[u8],
    lane: &[u8],
    lane_rec: &Record,
    handed_scope: Option<&ScopeRec>,
    unit_rec: &Record,
    notes: &[KeyedRecord],
    waits: &[KeyedRecord],
    findings: &[KeyedRecord],
) -> Vec<Block> {
    let brief = lane_rec
        .field(b"brief")
        .filter(|f| f.shape == Shape::Block)
        .and_then(|f| parse_brief(&f.body).ok())
        .unwrap_or_default();
    let goal = brief_goal(&brief);
    let sections = brief_report_sections(&brief);
    let mut blocks = Vec::new();
    let mut head = vec![lt::lane_head(lane, unit, &goal)];
    if !sections.is_empty() {
        head.push(lt::lane_report_sections(&lt::joined(&sections)));
    }
    blocks.push(Block::new(block_tag(b"state", None), head));

    let handed_from = lane_rec.value(b"handed_from");
    let (scope_label, objective, criteria) = if let Some(scope) = handed_scope {
        let objective = if scope.rec.value(b"status") == b"waiting" {
            waiting_scope_text(&scope.rec, scope_note_count(unit, scope, notes))
        } else {
            scope.rec.value(b"objective")
        };
        (scope.name.clone(), objective, scope.rec.value(b"criteria"))
    } else if handed_from == unit_address(unit) || after_scope_slash(&handed_from).is_none() {
        (lt::part_unit(), unit_rec.value(b"objective"), Vec::new())
    } else {
        let name = after_scope_slash(&handed_from).unwrap_or_default();
        (last_segment(&name), Vec::new(), Vec::new())
    };
    let mut handed_lines = vec![lt::lane_handed_from(&scope_label, &objective)];
    if !criteria.is_empty() {
        handed_lines.push(lt::lane_criteria(&criteria));
    }
    blocks.push(Block::new(block_tag(b"handed", None), handed_lines));

    let lane_waits: Vec<&KeyedRecord> = waits
        .iter()
        .filter(|(_, _, rec)| {
            rec.value(b"status") == b"open"
                && after_lane_slash(&rec.value(b"child")).as_deref() == Some(lane)
        })
        .collect();
    if !lane_waits.is_empty() {
        let mut sections: Vec<(Vec<u8>, Vec<Vec<u8>>)> = Vec::new();
        for (wkey, _, wrec) in &lane_waits {
            let line = open_wait_line_for(wkey, wrec);
            sections.push((last_segment(wkey), vec![line]));
        }
        for (i, (id, mut lines)) in sections.into_iter().enumerate() {
            let tag = if i == 0 {
                lines.insert(0, lt::sec_open_waits());
                block_tag(b"waits", None)
            } else {
                block_tag(b"waits", Some(&id))
            };
            blocks.push(Block::new(tag, lines));
        }
    }

    push_findings(&mut blocks, findings);
    blocks
}

/// Append the four mechanical fields to one JSON record object, each a string or null where the
/// record does not carry it (an unknown migrated time is null, never invented).
pub(crate) fn push_mechanical_json(out: &mut Vec<u8>, rec: &Record) {
    for name in [b"_born".as_slice(), b"_changed", b"_change", b"_version"] {
        out.push(b',');
        out.extend_from_slice(&jstr(name));
        out.push(b':');
        let value = rec.value(name);
        if value.is_empty() {
            out.extend_from_slice(b"null");
        } else {
            out.extend_from_slice(&jstr(&value));
        }
    }
}

fn json_bytes_value(rec: &Record, name: &[u8]) -> Vec<u8> {
    jstr(&rec.value(name))
}

fn json_opt_value(rec: &Record, name: &[u8]) -> Vec<u8> {
    let v = rec.value(name);
    if v.is_empty() {
        b"null".to_vec()
    } else {
        jstr(crate::wire::unit_text::said_plain(&v))
    }
}

fn json_note(id: &[u8], rec: &Record) -> Vec<u8> {
    let mut out = b"{\"id\":".to_vec();
    out.extend_from_slice(&jstr(id));
    out.extend_from_slice(b",\"text\":");
    out.extend_from_slice(&json_bytes_value(rec, b"text"));
    out.extend_from_slice(b",\"said_by\":");
    out.extend_from_slice(&json_bytes_value(rec, b"said_by"));
    out.extend_from_slice(b",\"about\":");
    out.extend_from_slice(&lt::json_string_list(&rec.values(b"about")));
    out.extend_from_slice(b",\"puts_right\":");
    out.extend_from_slice(&json_opt_value(rec, b"puts_right"));
    out.extend_from_slice(b",\"status\":");
    out.extend_from_slice(&json_bytes_value(rec, b"status"));
    out.extend_from_slice(b",\"left_why\":");
    out.extend_from_slice(&json_opt_value(rec, b"left_why"));
    out.extend_from_slice(b",\"refs\":");
    out.extend_from_slice(&lt::json_string_list(&rec_refs(rec)));
    push_mechanical_json(&mut out, rec);
    out.push(b'}');
    out
}

fn json_wait(id: &[u8], rec: &Record) -> Vec<u8> {
    let mut out = b"{\"id\":".to_vec();
    out.extend_from_slice(&jstr(id));
    out.extend_from_slice(b",\"on\":");
    out.extend_from_slice(&json_bytes_value(rec, b"on"));
    out.extend_from_slice(b",\"for\":");
    out.extend_from_slice(&json_bytes_value(rec, b"for"));
    out.extend_from_slice(b",\"about\":");
    out.extend_from_slice(&lt::json_string_list(&rec.values(b"about")));
    out.extend_from_slice(b",\"status\":");
    out.extend_from_slice(&json_bytes_value(rec, b"status"));
    out.extend_from_slice(b",\"what\":");
    out.extend_from_slice(&json_opt_value(rec, b"what"));
    out.extend_from_slice(b",\"read_at\":");
    out.extend_from_slice(&json_opt_value(rec, b"read_at"));
    out.extend_from_slice(b",\"finding\":");
    out.extend_from_slice(&json_opt_value(rec, b"finding"));
    out.extend_from_slice(b",\"child\":");
    out.extend_from_slice(&json_opt_value(rec, b"child"));
    out.extend_from_slice(b",\"why\":");
    out.extend_from_slice(&json_opt_value(rec, b"why"));
    push_mechanical_json(&mut out, rec);
    out.push(b'}');
    out
}

fn json_plan(rec: &Record) -> Vec<u8> {
    let plan = scope_plan(rec);
    let mut out = b"[".to_vec();
    for (i, item) in plan.iter().enumerate() {
        if i > 0 {
            out.push(b',');
        }
        out.extend_from_slice(b"{\"text\":");
        out.extend_from_slice(&jstr(&item.text));
        out.extend_from_slice(b",\"ticked\":");
        out.extend_from_slice(jbool(item.ticked));
        out.push(b'}');
    }
    out.push(b']');
    out
}

fn json_scope(unit: &[u8], scope: &ScopeRec, notes: &[KeyedRecord]) -> Vec<u8> {
    let rec = &scope.rec;
    let mut out = b"{\"slug\":".to_vec();
    out.extend_from_slice(&jstr(&scope.name));
    out.extend_from_slice(b",\"title\":");
    out.extend_from_slice(&json_bytes_value(rec, b"title"));
    out.extend_from_slice(b",\"objective\":");
    out.extend_from_slice(&json_bytes_value(rec, b"objective"));
    out.extend_from_slice(b",\"criteria\":");
    out.extend_from_slice(&json_bytes_value(rec, b"criteria"));
    out.extend_from_slice(b",\"description\":");
    out.extend_from_slice(&json_bytes_value(rec, b"description"));
    out.extend_from_slice(b",\"details\":");
    out.extend_from_slice(&json_bytes_value(rec, b"details"));
    out.extend_from_slice(b",\"status\":");
    out.extend_from_slice(&json_bytes_value(rec, b"status"));
    out.extend_from_slice(b",\"part_of\":");
    out.extend_from_slice(&json_bytes_value(rec, b"part_of"));
    out.extend_from_slice(b",\"outcome\":");
    out.extend_from_slice(&json_opt_value(rec, b"outcome"));
    out.extend_from_slice(b",\"dropped_why\":");
    out.extend_from_slice(&json_opt_value(rec, b"dropped_why"));
    out.extend_from_slice(b",\"refs\":");
    out.extend_from_slice(&lt::json_string_list(&rec_refs(rec)));
    out.extend_from_slice(b",\"plan\":");
    out.extend_from_slice(&json_plan(rec));
    out.extend_from_slice(b",\"notes\":[");
    let address = scope_address(unit, &scope.name);
    let mut first = true;
    for (nkey, _, nrec) in notes {
        if nrec.value(b"status") == b"in_front" && about_has_scope(nrec, &address, &scope.name) {
            if !first {
                out.push(b',');
            }
            first = false;
            out.extend_from_slice(&json_note(&last_segment(nkey), nrec));
        }
    }
    out.extend_from_slice(b"]");
    push_mechanical_json(&mut out, rec);
    out.push(b'}');
    out
}

pub(crate) fn json_finding(name: &[u8], rec: &Record) -> Vec<u8> {
    let mut out = b"{\"name\":".to_vec();
    out.extend_from_slice(&jstr(name));
    out.extend_from_slice(b",\"statement\":");
    out.extend_from_slice(&json_bytes_value(rec, b"statement"));
    out.extend_from_slice(b",\"said_by\":");
    out.extend_from_slice(&json_opt_value(rec, b"said_by"));
    out.extend_from_slice(b",\"reason\":");
    out.extend_from_slice(&json_opt_value(rec, b"reason"));
    out.extend_from_slice(b",\"ruled_out\":");
    out.extend_from_slice(&json_opt_value(rec, b"ruled_out"));
    out.extend_from_slice(b",\"settled_in\":");
    out.extend_from_slice(&json_opt_value(rec, b"settled_in"));
    out.extend_from_slice(b",\"digests\":");
    out.extend_from_slice(&lt::json_string_list(&rec.values(b"digests")));
    out.extend_from_slice(b",\"status\":");
    out.extend_from_slice(&json_bytes_value(rec, b"status"));
    out.extend_from_slice(b",\"successor\":");
    out.extend_from_slice(&json_opt_value(rec, b"successor"));
    out.extend_from_slice(b",\"withdrawn_why\":");
    out.extend_from_slice(&json_opt_value(rec, b"withdrawn_why"));
    out.extend_from_slice(b",\"refs\":");
    out.extend_from_slice(&lt::json_string_list(&rec_refs(rec)));
    out.extend_from_slice(b",\"has_details\":");
    out.extend_from_slice(jbool(!rec.value(b"details").is_empty()));
    push_mechanical_json(&mut out, rec);
    out.push(b'}');
    out
}

fn json_entry(slug: &[u8], rec: &Record) -> Vec<u8> {
    let mut out = b"{\"slug\":".to_vec();
    out.extend_from_slice(&jstr(slug));
    out.extend_from_slice(b",\"what\":");
    out.extend_from_slice(&json_bytes_value(rec, b"what"));
    out.extend_from_slice(b",\"date\":");
    out.extend_from_slice(&json_bytes_value(rec, b"date"));
    out.extend_from_slice(b",\"period\":");
    out.extend_from_slice(&json_opt_value(rec, b"period"));
    out.extend_from_slice(b",\"group\":");
    out.extend_from_slice(&json_opt_value(rec, b"group"));
    out.extend_from_slice(b",\"thread\":");
    out.extend_from_slice(&json_opt_value(rec, b"thread"));
    out.extend_from_slice(b",\"knowledge\":");
    out.extend_from_slice(jbool(rec.value(b"knowledge") == b"true"));
    out.extend_from_slice(b",\"rhythm\":");
    out.extend_from_slice(&json_opt_value(rec, b"rhythm"));
    out.extend_from_slice(b",\"closes\":");
    out.extend_from_slice(&lt::json_string_list(&rec.values(b"closes")));
    out.extend_from_slice(b",\"supersedes\":");
    out.extend_from_slice(&lt::json_string_list(&rec.values(b"supersedes")));
    out.extend_from_slice(b",\"status\":");
    out.extend_from_slice(&json_bytes_value(rec, b"status"));
    out.extend_from_slice(b",\"left_why\":");
    out.extend_from_slice(&json_opt_value(rec, b"left_why"));
    out.extend_from_slice(b",\"refs\":");
    out.extend_from_slice(&lt::json_string_list(&rec_refs(rec)));
    push_mechanical_json(&mut out, rec);
    out.push(b'}');
    out
}

fn json_arrival(a: &Arrival) -> Vec<u8> {
    let mut out = b"{\"about\":".to_vec();
    out.extend_from_slice(&lt::json_string_list(&a.about));
    out.extend_from_slice(b",\"about_label\":");
    out.extend_from_slice(&jstr(&a.about_label));
    out.extend_from_slice(b",\"kind\":");
    out.extend_from_slice(&jstr(&a.kind));
    out.extend_from_slice(b",\"wait\":");
    out.extend_from_slice(&jstr(&a.wait_id));
    out.extend_from_slice(b",\"on\":");
    out.extend_from_slice(&jstr(&a.on_phrase));
    out.extend_from_slice(b",\"time\":");
    out.extend_from_slice(&jstr(&a.time));
    out.extend_from_slice(b",\"what\":");
    out.extend_from_slice(&jstr(&a.what));
    out.extend_from_slice(b",\"read_at\":");
    out.extend_from_slice(&jstr(&a.read_at));
    out.push(b'}');
    out
}

fn json_array(items: Vec<Vec<u8>>) -> Vec<u8> {
    let mut out = vec![b'['];
    for (i, item) in items.into_iter().enumerate() {
        if i > 0 {
            out.push(b',');
        }
        out.extend_from_slice(&item);
    }
    out.push(b']');
    out
}

fn json_unit(view: &UnitView<'_>, arrived: &[Arrival]) -> Vec<u8> {
    let UnitView {
        unit,
        unit_rec,
        scopes,
        notes,
        waits,
        findings,
        entries,
        master,
        refs,
        rhythm,
    } = *view;
    let mut out = b"{\"unit\":".to_vec();
    out.extend_from_slice(&jstr(unit));
    out.extend_from_slice(b",\"objective\":");
    out.extend_from_slice(&json_bytes_value(unit_rec, b"objective"));
    out.extend_from_slice(b",\"status\":");
    out.extend_from_slice(&json_bytes_value(unit_rec, b"status"));
    let part_of = unit_rec.value(b"part_of");
    out.extend_from_slice(b",\"part_of\":");
    if part_of.is_empty() || part_of == b"none" {
        out.extend_from_slice(b"null");
    } else {
        out.extend_from_slice(&jstr(&part_of));
    }
    out.extend_from_slice(b",\"next\":");
    match crate::units::next_move_suffix(unit, scopes) {
        None => out.extend_from_slice(b"null"),
        Some(chain) => out.extend_from_slice(&jstr(&chain)),
    }
    out.extend_from_slice(b",\"new_from_outside\":");
    out.extend_from_slice(&json_array(arrived.iter().map(json_arrival).collect()));
    out.extend_from_slice(b",\"part_of_units\":");
    match master {
        None => out.extend_from_slice(b"null"),
        Some(m) => {
            out.extend_from_slice(b"{\"unit\":");
            out.extend_from_slice(&jstr(&m.master));
            out.extend_from_slice(b",\"scope\":");
            out.extend_from_slice(&jstr(&m.scope));
            out.extend_from_slice(b",\"scopes\":[");
            for (i, s) in m.scopes.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                out.extend_from_slice(b"{\"slug\":");
                out.extend_from_slice(&jstr(&s.name));
                out.extend_from_slice(b",\"status\":");
                out.extend_from_slice(&json_bytes_value(&s.rec, b"status"));
                out.extend_from_slice(b",\"objective\":");
                out.extend_from_slice(&json_bytes_value(&s.rec, b"objective"));
                push_mechanical_json(&mut out, &s.rec);
                out.push(b'}');
            }
            out.extend_from_slice(b"],\"findings\":[");
            let mut first = true;
            for (key, _, rec) in &m.findings {
                if !finding_stands(rec) {
                    continue;
                }
                if !first {
                    out.push(b',');
                }
                first = false;
                out.extend_from_slice(b"{\"name\":");
                out.extend_from_slice(&jstr(&last_segment(key)));
                out.extend_from_slice(b",\"status\":");
                out.extend_from_slice(&json_bytes_value(rec, b"status"));
                out.extend_from_slice(b",\"statement\":");
                out.extend_from_slice(&json_bytes_value(rec, b"statement"));
                out.extend_from_slice(b",\"has_details\":");
                out.extend_from_slice(jbool(!rec.value(b"details").is_empty()));
                push_mechanical_json(&mut out, rec);
                out.push(b'}');
            }
            out.extend_from_slice(b"]}");
        }
    }
    out.extend_from_slice(b",\"ref_units\":[");
    for (i, r) in refs.iter().enumerate() {
        if i > 0 {
            out.push(b',');
        }
        out.extend_from_slice(b"{\"unit\":");
        out.extend_from_slice(&jstr(&r.unit));
        out.extend_from_slice(b",\"scopes\":[");
        for (j, s) in r.scopes.iter().enumerate() {
            if j > 0 {
                out.push(b',');
            }
            out.extend_from_slice(b"{\"slug\":");
            out.extend_from_slice(&jstr(&s.name));
            out.extend_from_slice(b",\"status\":");
            out.extend_from_slice(&json_bytes_value(&s.rec, b"status"));
            out.extend_from_slice(b",\"objective\":");
            out.extend_from_slice(&json_bytes_value(&s.rec, b"objective"));
            push_mechanical_json(&mut out, &s.rec);
            out.push(b'}');
        }
        out.extend_from_slice(b"],\"findings\":[");
        let mut first = true;
        for (key, _, rec) in &r.findings {
            if !finding_stands(rec) {
                continue;
            }
            if !first {
                out.push(b',');
            }
            first = false;
            out.extend_from_slice(b"{\"name\":");
            out.extend_from_slice(&jstr(&last_segment(key)));
            out.extend_from_slice(b",\"status\":");
            out.extend_from_slice(&json_bytes_value(rec, b"status"));
            out.extend_from_slice(b",\"statement\":");
            out.extend_from_slice(&json_bytes_value(rec, b"statement"));
            out.extend_from_slice(b",\"has_details\":");
            out.extend_from_slice(jbool(!rec.value(b"details").is_empty()));
            push_mechanical_json(&mut out, rec);
            out.push(b'}');
        }
        out.extend_from_slice(b"]}");
    }
    out.extend_from_slice(b"]");
    let in_hand_scopes: Vec<Vec<u8>> = scopes
        .iter()
        .filter(|s| s.rec.value(b"status") == b"in_hand")
        .map(|s| json_scope(unit, s, notes))
        .collect();
    out.extend_from_slice(b",\"in_hand\":");
    out.extend_from_slice(&json_array(in_hand_scopes));
    let waiting: Vec<Vec<u8>> = scopes
        .iter()
        .filter(|s| s.rec.value(b"status") == b"waiting")
        .map(|s| json_scope(unit, s, notes))
        .collect();
    out.extend_from_slice(b",\"waiting\":");
    out.extend_from_slice(&json_array(waiting));
    let open_waits: Vec<Vec<u8>> = waits
        .iter()
        .filter(|(_, _, rec)| rec.value(b"status") == b"open")
        .map(|(key, _, rec)| json_wait(&last_segment(key), rec))
        .collect();
    out.extend_from_slice(b",\"open_waits\":");
    out.extend_from_slice(&json_array(open_waits));
    let about_no_scope: Vec<Vec<u8>> = if unit_rec.value(b"status") == b"closed" {
        Vec::new()
    } else {
        notes
            .iter()
            .filter(|(_, _, rec)| {
                rec.value(b"status") == b"in_front" && about_values(rec).is_empty()
            })
            .map(|(key, _, rec)| json_note(&last_segment(key), rec))
            .collect()
    };
    out.extend_from_slice(b",\"about_no_scope\":");
    out.extend_from_slice(&json_array(about_no_scope));
    let live: Vec<Vec<u8>> = live_findings(findings)
        .iter()
        .map(|(name, rec)| json_finding(name, rec))
        .collect();
    out.extend_from_slice(b",\"findings\":");
    out.extend_from_slice(&json_array(live));
    let concluded: Vec<Vec<u8>> = scopes
        .iter()
        .filter(|s| matches!(s.rec.value(b"status").as_slice(), b"concluded" | b"dropped"))
        .map(|s| json_scope(unit, s, notes))
        .collect();
    out.extend_from_slice(b",\"concluded_or_dropped\":");
    out.extend_from_slice(&json_array(concluded));
    let old: Vec<Vec<u8>> = entries
        .iter()
        .filter(|(_, _, rec)| rec.value(b"status") == b"in_front")
        .map(|(key, _, rec)| json_entry(&last_segment(key), rec))
        .collect();
    out.extend_from_slice(b",\"old_entries\":");
    out.extend_from_slice(&json_array(old));
    out.extend_from_slice(b",\"rhythm\":");
    out.extend_from_slice(&jstr(rhythm));
    push_mechanical_json(&mut out, unit_rec);
    out.push(b'}');
    out
}

fn json_lane(
    unit: &[u8],
    lane: &[u8],
    lane_rec: &Record,
    handed_scope: Option<&ScopeRec>,
    unit_rec: &Record,
    findings: &[KeyedRecord],
) -> Vec<u8> {
    let brief = lane_rec
        .field(b"brief")
        .filter(|f| f.shape == Shape::Block)
        .and_then(|f| parse_brief(&f.body).ok())
        .unwrap_or_default();
    let goal = brief_goal(&brief);
    let sections = brief_report_sections(&brief);
    let mut out = b"{\"lane\":".to_vec();
    out.extend_from_slice(&jstr(lane));
    out.extend_from_slice(b",\"unit\":");
    out.extend_from_slice(&jstr(unit));
    out.extend_from_slice(b",\"goal\":");
    out.extend_from_slice(&jstr(&goal));
    out.extend_from_slice(b",\"report_sections\":");
    out.extend_from_slice(&lt::json_string_list(&sections));
    out.extend_from_slice(b",\"handed_from\":");
    let handed_from = lane_rec.value(b"handed_from");
    let (scope_name, objective, criteria) = if let Some(scope) = handed_scope {
        (
            scope.name.clone(),
            scope.rec.value(b"objective"),
            scope.rec.value(b"criteria"),
        )
    } else if handed_from == unit_address(unit) || after_scope_slash(&handed_from).is_none() {
        (lt::part_unit(), unit_rec.value(b"objective"), Vec::new())
    } else {
        (last_segment(&handed_from), Vec::new(), Vec::new())
    };
    out.extend_from_slice(b"{\"scope\":");
    out.extend_from_slice(&jstr(&scope_name));
    out.extend_from_slice(b",\"objective\":");
    out.extend_from_slice(&jstr(&objective));
    out.extend_from_slice(b",\"criteria\":");
    out.extend_from_slice(&jstr(&criteria));
    out.push(b'}');
    let live: Vec<Vec<u8>> = live_findings(findings)
        .iter()
        .map(|(name, rec)| json_finding(name, rec))
        .collect();
    out.extend_from_slice(b",\"findings\":");
    out.extend_from_slice(&json_array(live));
    push_mechanical_json(&mut out, lane_rec);
    out.push(b'}');
    out
}

struct Built {
    tagged: Vec<u8>,
    json: Vec<u8>,
}

fn build_lane(data: &Data, unit: &[u8], lane: &[u8], unit_rec: &Record) -> Result<Built, Decision> {
    let function = Function::RecordLoad;
    let lane_key = record_name(&[unit, b"lane", lane]);
    let Some(lane_bytes) = need_value(data, &lane_key, function)? else {
        return Err(refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            lt::load_lane_missing(lane, unit),
        ));
    };
    let lane_rec = parsed(&lane_bytes, function, ACT_LOAD)?;
    let handed_from = lane_rec.value(b"handed_from");
    let handed_scope = if let Some((owner, name)) = parse_part_of(&handed_from) {
        if owner == unit {
            let key = record_name(&[unit, b"scope", &name]);
            if let Some(bytes) = need_value(data, &key, function)? {
                let rec = parsed(&bytes, function, ACT_LOAD)?;
                Some(ScopeRec {
                    name,
                    key,
                    bytes,
                    rec,
                })
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };
    let mut notes = load_prefix(
        data,
        &record_name(&[unit, b"note", b""]),
        function,
        ACT_LOAD,
    )?;
    sort_keyed(&mut notes);
    let mut waits = load_prefix(
        data,
        &record_name(&[unit, b"wait", b""]),
        function,
        ACT_LOAD,
    )?;
    sort_keyed(&mut waits);
    let mut findings = load_prefix(
        data,
        &record_name(&[unit, b"finding", b""]),
        function,
        ACT_LOAD,
    )?;
    sort_keyed(&mut findings);
    let blocks = build_lane_blocks(
        unit,
        lane,
        &lane_rec,
        handed_scope.as_ref(),
        unit_rec,
        &notes,
        &waits,
        &findings,
    );
    let tagged = tagged_view(&blocks);
    let json = json_lane(
        unit,
        lane,
        &lane_rec,
        handed_scope.as_ref(),
        unit_rec,
        &findings,
    );
    let mut json_out = json;
    json_out.push(b'\n');
    Ok(Built {
        tagged,
        json: json_out,
    })
}

fn build_unit(job: &RecordJob, data: &Data) -> Result<Built, Decision> {
    let function = Function::RecordLoad;
    let Some(unit) = job.operand(0) else {
        return Err(refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            lt::load_unit_missing(b""),
        ));
    };
    let Some(unit_rec) = load_unit(data, unit, function, ACT_LOAD)? else {
        return Err(refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            lt::load_unit_missing(unit),
        ));
    };
    if let Some(lane) = job.lane.as_deref() {
        return build_lane(data, unit, lane, &unit_rec.rec);
    }
    let mut scopes = load_scopes(data, unit, function, ACT_LOAD)?;
    sort_scopes(&mut scopes);
    let mut notes = load_prefix(
        data,
        &record_name(&[unit, b"note", b""]),
        function,
        ACT_LOAD,
    )?;
    sort_keyed(&mut notes);
    let mut waits = load_prefix(
        data,
        &record_name(&[unit, b"wait", b""]),
        function,
        ACT_LOAD,
    )?;
    sort_keyed(&mut waits);
    let mut findings = load_prefix(
        data,
        &record_name(&[unit, b"finding", b""]),
        function,
        ACT_LOAD,
    )?;
    sort_keyed(&mut findings);
    let mut entries = load_prefix(
        data,
        &record_name(&[unit, b"entry", b""]),
        function,
        ACT_LOAD,
    )?;
    sort_keyed(&mut entries);
    let master = load_master(data, unit, &unit_rec.rec, function)?;
    let refs = load_ref_units(data, unit, &unit_rec.rec, function)?;
    let rhythm = rhythm_line_for(data, unit, &unit_rec.rec)?;
    let arrived = arrivals(unit, &unit_rec.rec, &scopes, &waits);
    let view = UnitView {
        unit,
        unit_rec: &unit_rec.rec,
        scopes: &scopes,
        notes: &notes,
        waits: &waits,
        findings: &findings,
        entries: &entries,
        master: master.as_ref(),
        refs: &refs,
        rhythm: &rhythm,
    };
    let blocks = build_unit_blocks(&view);
    let tagged = tagged_view(&blocks);
    let json = json_unit(&view, &arrived);
    let mut json_out = json;
    json_out.push(b'\n');
    Ok(Built {
        tagged,
        json: json_out,
    })
}

fn parse_page_operand(job: &RecordJob) -> Result<Option<u64>, Vec<u8>> {
    match job.operand(1) {
        None => Ok(None),
        Some(raw) => {
            if raw.is_empty() || !raw.iter().all(u8::is_ascii_digit) {
                return Err(raw.to_vec());
            }
            let text = std::str::from_utf8(raw).map_err(|_| raw.to_vec())?;
            let n = text.parse::<u64>().map_err(|_| raw.to_vec())?;
            if n == 0 {
                return Err(raw.to_vec());
            }
            Ok(Some(n))
        }
    }
}

/// Decide `ctx unit load`: read the unit's records and the one rhythm answer the line needs, build
/// the tagged view or the JSON object, and refuse a unit that names nothing, a lane that names
/// nothing, or a page that is not a positive whole number of the load's pages.
///
/// # Errors
///
/// Returns the refusal or the group, prefix, or rhythm lack the loop must answer first.
pub fn decide_load(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordLoad;
    let unit = job.operand(0).unwrap_or(b"");
    let page = match parse_page_operand(job) {
        Ok(p) => p,
        Err(raw) => {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                lt::load_bad_page(&raw, unit),
            )
        }
    };
    let built = match build_unit(job, data) {
        Ok(b) => b,
        Err(d) => return d,
    };
    if let Some(p) = page {
        let plan = paginate(&built.tagged);
        let pages = plan.count() as u64;
        if p > pages {
            let raw = job.operand(1).unwrap_or(b"");
            return refuse_text(function, ERR_INVALID_ARGUMENT, lt::load_bad_page(raw, unit));
        }
    }
    Decision::Planned(Plan::read())
}

/// Answer `ctx unit load` after its read decision: the tagged view for the app to page, or the
/// compact JSON object with `--json`.
pub fn answer_load(
    job: &RecordJob,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let built = build_unit(job, data).ok()?;
    let out = if job.json { built.json } else { built.tagged };
    Some(record_answer(Function::RecordLoad, out, Vec::new()))
}
