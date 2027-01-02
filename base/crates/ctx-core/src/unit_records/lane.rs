//! Family four: the lane's delegate, record, and report. Pure decisions over the job and the
//! data handed in; answers read the pre-landing data and the plan's landing bytes.

use crate::contract::{
    Answer, Data, Decision, Function, HookTell, Landing, Plan, ERR_ENTITY_EXISTS,
    ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION,
};
use crate::job::RecordJob;
use crate::record_write::plan::RecordPlan;
use crate::store_text::{Action, Record};
use crate::unit_records::stamp::resolve_stamp;
use crate::unit_records::{
    brief_report_sections, builtin_refs, check_address_ref, emit_brief, emit_report,
    hook_scope_in_hand, in_hand, max_generated, mint_generated, need_decl, need_prefix,
    need_unit_ctx, need_value, parse_brief, parsed, plan_fields, plan_fields_unwalked,
    record_answer, record_name, record_unit_op, refuse_text, scope_address, unit_address,
    BriefLine, InHand, PlanBase, ReportSection, ScopeRec, ALIAS_FILL_UNIT_FLAG,
};
use crate::wire::unit_text;

fn done(plans: Vec<RecordPlan>, hooks: Vec<HookTell>) -> Decision {
    let mut writes = Vec::new();
    for p in plans {
        writes.extend(p.actions);
    }
    Decision::Planned(Plan {
        writes,
        upkeep: None,
        hooks,
    })
}

fn prefix_keys(data: &Data, prefix: &[u8]) -> Vec<Vec<u8>> {
    let k = crate::contract::Key::new(prefix.to_vec());
    match data.prefix(&k) {
        Some(crate::contract::ListAnswer::Keys(keys)) => keys.clone(),
        _ => Vec::new(),
    }
}

fn data_bytes(data: &Data, key: &[u8]) -> Option<Vec<u8>> {
    let gk = crate::contract::Key::new(key.to_vec());
    match data.value(&gk) {
        Some(crate::contract::Fetched::Value(v)) => Some(v.to_vec()),
        _ => None,
    }
}

fn has_break(v: &[u8]) -> bool {
    v.contains(&b'\n') || v.contains(&b'\r')
}

fn lane_operand(job: &RecordJob, function: Function, act: &[u8]) -> Result<Vec<u8>, Decision> {
    let raw = job.operand(1).unwrap_or(b"");
    if raw.is_empty() || raw.contains(&b'/') || !crate::contract::ident_valid(raw) {
        return Err(refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::bad_name(act, raw, b"lane"),
        ));
    }
    Ok(raw.to_vec())
}

fn lane_key_of(unit: &[u8], lane: &[u8]) -> Vec<u8> {
    record_name(&[unit, b"lane", lane])
}

fn journal_prefix(unit: &[u8], lane: &[u8]) -> Vec<u8> {
    record_name(&[unit, b"lane", lane, b"journal", b""])
}

fn wait_prefix(unit: &[u8]) -> Vec<u8> {
    record_name(&[unit, b"wait", b""])
}

fn lane_address(unit: &[u8], lane: &[u8]) -> Vec<u8> {
    let mut out = b"unit#".to_vec();
    out.extend_from_slice(&lane_key_of(unit, lane));
    out
}

fn report_address(unit: &[u8], lane: &[u8]) -> Vec<u8> {
    let mut out = lane_address(unit, lane);
    out.extend_from_slice(b"/report");
    out
}

fn tail_of(key: &[u8]) -> Vec<u8> {
    key.rsplit(|&c| c == b'/').next().unwrap_or(key).to_vec()
}

fn find_scope<'a>(scopes: &'a [ScopeRec], name: &[u8]) -> Option<&'a ScopeRec> {
    scopes.iter().find(|s| s.name == name)
}

fn handed_resolve(
    ctx: &crate::unit_records::scope::Ctx,
    unit: &[u8],
    function: Function,
    raw: &[u8],
) -> Result<Option<Vec<u8>>, Decision> {
    let head = scope_address(unit, b"");
    if let Some(name) = raw.strip_prefix(&head[..]) {
        if find_scope(&ctx.scopes, name).is_some() {
            return Ok(Some(scope_address(unit, name)));
        }
        return Err(refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            unit_text::lane_delegate_part_of_missing(raw, unit),
        ));
    }
    if find_scope(&ctx.scopes, raw).is_some() {
        return Ok(Some(scope_address(unit, raw)));
    }
    Err(refuse_text(
        function,
        ERR_ENTITY_NOT_FOUND,
        unit_text::lane_delegate_part_of_missing(raw, unit),
    ))
}

fn handed_display(handed_from: &[u8], unit: &[u8]) -> Vec<u8> {
    if handed_from == unit_address(unit) {
        return unit_text::lane_unit_display().to_vec();
    }
    let head = scope_address(unit, b"");
    if let Some(name) = handed_from.strip_prefix(&head[..]) {
        return name.to_vec();
    }
    tail_of(handed_from)
}

fn handed_about(handed_from: &[u8], unit: &[u8]) -> Vec<u8> {
    if handed_from == unit_address(unit) {
        return b"none".to_vec();
    }
    let head = scope_address(unit, b"");
    if let Some(name) = handed_from.strip_prefix(&head[..]) {
        return name.to_vec();
    }
    tail_of(handed_from)
}

fn section_fix(name: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = name
        .iter()
        .map(|&c| {
            if c.is_ascii_alphanumeric() || c == b'_' || c == b'-' {
                c
            } else {
                b'-'
            }
        })
        .collect();
    if out.first().is_none_or(|c| !c.is_ascii_alphanumeric()) {
        let mut pref = b"SECTION-".to_vec();
        pref.extend_from_slice(&out);
        out = pref;
    }
    out
}

fn stored_brief_sections(rec: &Record) -> Vec<Vec<u8>> {
    let lines = rec
        .field(b"brief")
        .filter(|f| f.shape == crate::store_text::Shape::Block)
        .and_then(|f| parse_brief(&f.body).ok())
        .unwrap_or_default();
    brief_report_sections(&lines)
}

fn family_stem(name: &[u8]) -> Option<&[u8]> {
    let stem = name.strip_suffix(b"_N")?;
    if stem.is_empty() {
        None
    } else {
        Some(stem)
    }
}

fn family_member(name: &[u8], stem: &[u8]) -> bool {
    name.strip_prefix(stem)
        .and_then(|r| r.strip_prefix(b"_"))
        .is_some_and(|digits| !digits.is_empty() && digits.iter().all(u8::is_ascii_digit))
}

fn text_empty(text: &[u8]) -> bool {
    text.iter().all(u8::is_ascii_whitespace)
}

fn last_section<'a>(sections: &'a [ReportSection], name: &[u8]) -> Option<&'a ReportSection> {
    sections.iter().rev().find(|s| s.name == name)
}

fn missing_sections(sections: &[ReportSection], brief_sections: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut missing = Vec::new();
    for b in brief_sections {
        let met = if let Some(stem) = family_stem(b) {
            sections
                .iter()
                .filter(|s| family_member(&s.name, stem))
                .any(|s| {
                    last_section(sections, &s.name).is_some_and(|last| !text_empty(&last.text))
                })
        } else {
            last_section(sections, b).is_some_and(|s| !text_empty(&s.text))
        };
        if !met {
            missing.push(b.clone());
        }
    }
    missing
}

fn flush_section(sections: &mut [ReportSection], idx: usize, text_lines: &mut Vec<Vec<u8>>) {
    while text_lines.last().is_some_and(|l| l.is_empty()) {
        text_lines.pop();
    }
    if let Some(prev) = sections.get_mut(idx) {
        prev.text = text_lines.join(&b'\n');
    }
    text_lines.clear();
}

fn trim_trailing_newlines(mut v: Vec<u8>) -> Vec<u8> {
    while matches!(v.last(), Some(b'\n' | b'\r')) {
        v.pop();
    }
    v
}

fn section_inline(line: &[u8], name: &[u8]) -> Vec<u8> {
    let tail = line.get(name.len()..).unwrap_or(b"");
    let after = tail.strip_prefix(b" ::").unwrap_or(b"");
    let trimmed_lead: Vec<u8> = after
        .iter()
        .copied()
        .skip_while(u8::is_ascii_whitespace)
        .collect();
    trimmed_lead
        .into_iter()
        .rev()
        .skip_while(u8::is_ascii_whitespace)
        .collect::<Vec<u8>>()
        .into_iter()
        .rev()
        .collect()
}

/// Parse a lane report body into its stored labelled parts: a head opens at column 0 as
/// `NAME ::`, its text after the two colons or indented below; a name given twice is judged by
/// its last head, replacing the earlier head's text so one stored part stands per name. Text
/// before any head is kept as the `REPORT` part (`BODY` when a section is named `REPORT`), and a
/// body with no section head at all is kept whole as `REPORT`. Sections the brief does not name
/// are stored as written; the caller checks only the brief's named sections.
fn parse_report_body(body: &[u8]) -> Vec<ReportSection> {
    let mut sections: Vec<ReportSection> = Vec::new();
    let mut text_lines: Vec<Vec<u8>> = Vec::new();
    let mut preamble: Vec<Vec<u8>> = Vec::new();
    let mut current: Option<usize> = None;
    for raw in body.split(|&c| c == b'\n') {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        if current.is_none() {
            if !matches!(line.first(), Some(b' ') | Some(b'\t')) {
                if let Some(name) = crate::lanes::section_head(line) {
                    let idx = match sections.iter().position(|s| s.name == name) {
                        Some(k) => {
                            sections[k].text.clear();
                            k
                        }
                        None => {
                            sections.push(ReportSection {
                                name: name.to_vec(),
                                text: Vec::new(),
                            });
                            sections.len().saturating_sub(1)
                        }
                    };
                    current = Some(idx);
                    let inline = section_inline(line, name);
                    if !inline.is_empty() {
                        text_lines.push(inline);
                    }
                    continue;
                }
            }
            preamble.push(line.to_vec());
            continue;
        }
        let indented = matches!(line.first(), Some(b' ') | Some(b'\t'));
        if !indented {
            if let Some(name) = crate::lanes::section_head(line) {
                if let Some(idx) = current {
                    flush_section(&mut sections, idx, &mut text_lines);
                }
                let idx = match sections.iter().position(|s| s.name == name) {
                    Some(k) => {
                        sections[k].text.clear();
                        k
                    }
                    None => {
                        sections.push(ReportSection {
                            name: name.to_vec(),
                            text: Vec::new(),
                        });
                        sections.len().saturating_sub(1)
                    }
                };
                current = Some(idx);
                let inline = section_inline(line, name);
                if !inline.is_empty() {
                    text_lines.push(inline);
                }
                continue;
            }
            // A column-zero line inside a section that is no head stays that section's text.
            text_lines.push(line.to_vec());
            continue;
        }
        let text = if let Some(r) = line.strip_prefix(b"  ") {
            r
        } else if let Some(r) = line.strip_prefix(b"\t") {
            r
        } else {
            line
        };
        text_lines.push(text.to_vec());
    }
    if let Some(idx) = current {
        flush_section(&mut sections, idx, &mut text_lines);
    }
    if sections.is_empty() {
        if body.iter().all(u8::is_ascii_whitespace) {
            return Vec::new();
        }
        return vec![ReportSection {
            name: b"REPORT".to_vec(),
            text: trim_trailing_newlines(body.to_vec()),
        }];
    }
    if !preamble.is_empty() {
        let name = if sections.iter().any(|s| s.name == b"REPORT") {
            b"BODY".to_vec()
        } else {
            b"REPORT".to_vec()
        };
        sections.insert(
            0,
            ReportSection {
                name,
                text: preamble.join(&b'\n'),
            },
        );
    }
    sections
}

fn check_flag_values(job: &RecordJob, function: Function, act: &[u8]) -> Result<(), Decision> {
    for f in &job.flags {
        let Some(v) = f.value.as_deref() else {
            continue;
        };
        if has_break(v) {
            return Err(refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::lane_value_one_line(act, &f.name),
            ));
        }
        if std::str::from_utf8(v).is_err() {
            return Err(refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::lane_value_not_utf8(act, &f.name),
            ));
        }
    }
    Ok(())
}

fn single_flag<'a>(
    job: &'a RecordJob,
    function: Function,
    act: &[u8],
    name: &[u8],
) -> Result<Option<&'a [u8]>, Decision> {
    let vals: Vec<&[u8]> = job
        .flag_values(name)
        .into_iter()
        .filter(|v| !v.is_empty())
        .collect();
    if vals.len() > 1 {
        return Err(refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::lane_flag_twice(name),
        ));
    }
    let _ = act;
    Ok(vals.first().copied())
}

fn multi_flag<'a>(job: &'a RecordJob, name: &[u8]) -> Vec<&'a [u8]> {
    job.flag_values(name)
        .into_iter()
        .filter(|v| !v.is_empty())
        .collect()
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn epoch_from_now(now: &[u8]) -> Option<u64> {
    let s = std::str::from_utf8(now).ok()?;
    let date = s.get(0..10)?;
    let time = s.get(11..19)?;
    let y: i64 = date.get(0..4)?.parse().ok()?;
    let m: i64 = date.get(5..7)?.parse().ok()?;
    let d: i64 = date.get(8..10)?.parse().ok()?;
    let hh: i64 = time.get(0..2)?.parse().ok()?;
    let mm: i64 = time.get(3..5)?.parse().ok()?;
    let ss: i64 = time.get(6..8)?.parse().ok()?;
    let secs = days_from_civil(y, m, d) * 86400 + hh * 3600 + mm * 60 + ss;
    u64::try_from(secs).ok()
}

fn mint_slug(existing: &[Vec<u8>], today: &[u8], epoch: u64) -> Vec<u8> {
    let mut s = today.to_vec();
    s.extend_from_slice(b"-event-");
    s.extend_from_slice(epoch.to_string().as_bytes());
    while existing.iter().any(|k| k == &s) {
        s.extend_from_slice(b"-1");
    }
    s
}

fn existing_slugs(keys: &[Vec<u8>]) -> Vec<Vec<u8>> {
    keys.iter().map(|k| tail_of(k)).collect()
}

fn lane_record_of(
    data: &Data,
    unit: &[u8],
    lane: &[u8],
    function: Function,
    act: &[u8],
) -> Result<Option<(Vec<u8>, Record)>, Decision> {
    let key = lane_key_of(unit, lane);
    let Some(bytes) = need_value(data, &key, function)? else {
        return Ok(None);
    };
    let rec = parsed(&bytes, function, act)?;
    Ok(Some((bytes, rec)))
}

fn is_started(
    data: &Data,
    unit: &[u8],
    lane: &[u8],
    rec: &Record,
    function: Function,
    act: &[u8],
) -> Result<bool, Decision> {
    let keys = need_prefix(data, &journal_prefix(unit, lane), function, act)?;
    if !keys.is_empty() {
        return Ok(true);
    }
    if let Some(f) = rec.field(b"report") {
        if !f.body.is_empty() {
            return Ok(true);
        }
    }
    Ok(false)
}

struct LaneWait {
    id: Vec<u8>,
    key: Vec<u8>,
    bytes: Vec<u8>,
}

fn lane_child(unit: &[u8], lane: &[u8]) -> Vec<u8> {
    lane_address(unit, lane)
}

fn find_wait_on_lane(
    data: &Data,
    unit: &[u8],
    lane: &[u8],
    only_open: bool,
    function: Function,
    act: &[u8],
) -> Result<Option<LaneWait>, Decision> {
    let keys = need_prefix(data, &wait_prefix(unit), function, act)?;
    let child = lane_child(unit, lane);
    let mut fallback: Option<LaneWait> = None;
    for key in keys {
        let Some(bytes) = need_value(data, &key, function)? else {
            continue;
        };
        let rec = parsed(&bytes, function, act)?;
        if rec.value(b"child") != child {
            continue;
        }
        let open = rec.value(b"status") == b"open";
        if open {
            let _ = open;
            return Ok(Some(LaneWait {
                id: tail_of(&key),
                key,
                bytes,
            }));
        }
        if !only_open && fallback.is_none() {
            fallback = Some(LaneWait {
                id: tail_of(&key),
                key,
                bytes,
            });
        }
    }
    Ok(fallback)
}

// ---------------------------------------------------------------- delegate

/// Decide `ctx unit lane delegate`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_lane_delegate(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordLaneDelegate;
    let act: &[u8] = unit_text::ACT_LANE_DELEGATE;
    let unit = match record_unit_op(job, function, act) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let lane = match lane_operand(job, function, act) {
        Ok(l) => l,
        Err(d) => return d,
    };
    if let Err(d) = check_flag_values(job, function, act) {
        return d;
    }
    let replace_count = job.flags.iter().filter(|f| f.name == b"replace").count();
    if replace_count > 1 {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::lane_flag_twice(b"replace"),
        );
    }
    let replace = job.has_flag(b"replace");
    let goal = match single_flag(job, function, act, b"goal") {
        Ok(v) => v.map(<[u8]>::to_vec),
        Err(d) => return d,
    };
    let branch = match single_flag(job, function, act, b"branch") {
        Ok(v) => v.map(<[u8]>::to_vec),
        Err(d) => return d,
    };
    let writes = match single_flag(job, function, act, b"writes") {
        Ok(v) => v.map(<[u8]>::to_vec),
        Err(d) => return d,
    };
    let rhythm_raw = match single_flag(job, function, act, b"rhythm") {
        Ok(v) => v.map(<[u8]>::to_vec),
        Err(d) => return d,
    };
    let substrate = match single_flag(job, function, act, b"substrate") {
        Ok(v) => v.map(<[u8]>::to_vec),
        Err(d) => return d,
    };
    let part_of_raw = match single_flag(job, function, act, b"part-of") {
        Ok(v) => v.map(<[u8]>::to_vec),
        Err(d) => return d,
    };
    let scopes: Vec<Vec<u8>> = multi_flag(job, b"scope")
        .into_iter()
        .map(<[u8]>::to_vec)
        .collect();
    let report_vals: Vec<Vec<u8>> = multi_flag(job, b"report")
        .into_iter()
        .map(<[u8]>::to_vec)
        .collect();
    for (flag, present) in [
        (b"goal".as_slice(), goal.is_some()),
        (b"branch".as_slice(), branch.is_some()),
        (b"writes".as_slice(), writes.is_some()),
        (b"scope".as_slice(), !scopes.is_empty()),
        (b"report".as_slice(), !report_vals.is_empty()),
    ] {
        if !present {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::lane_delegate_missing(flag, unit_text::lane_flag_purpose(flag)),
            );
        }
    }
    let Some(goal) = goal else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::lane_delegate_missing(b"goal", unit_text::lane_flag_purpose(b"goal")),
        );
    };
    let Some(branch) = branch else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::lane_delegate_missing(b"branch", unit_text::lane_flag_purpose(b"branch")),
        );
    };
    let Some(writes) = writes else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::lane_delegate_missing(b"writes", unit_text::lane_flag_purpose(b"writes")),
        );
    };

    let mut sections: Vec<Vec<u8>> = Vec::new();
    for v in &report_vals {
        let named = crate::lanes::report_value_section(v);
        let name = named.unwrap_or(v.as_slice());
        if !crate::lanes::section_name_ok(name) {
            let fix = section_fix(name);
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::lane_delegate_bad_name(name, &fix),
            );
        }
        if named.is_none() {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::lane_delegate_name_alone(name),
            );
        }
        if !sections.iter().any(|s| s == name) {
            sections.push(name.to_vec());
        }
    }

    let ctx = match need_unit_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    if crate::unit_records::scope::is_closed(&ctx) {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::closed_unit(&unit),
        );
    }
    let existing = match lane_record_of(data, &unit, &lane, function, act) {
        Ok(v) => v,
        Err(d) => return d,
    };
    if replace {
        let Some((_, old_rec)) = existing.as_ref() else {
            return refuse_text(
                function,
                ERR_ENTITY_NOT_FOUND,
                unit_text::lane_delegate_replace_missing(&lane, &unit),
            );
        };
        match is_started(data, &unit, &lane, old_rec, function, act) {
            Ok(true) => {
                return refuse_text(
                    function,
                    ERR_INVALID_TRANSITION,
                    unit_text::lane_delegate_started(&lane),
                );
            }
            Ok(false) => {}
            Err(d) => return d,
        }
        if let Some(raw) = part_of_raw.as_deref() {
            let resolved = match handed_resolve(&ctx, &unit, function, raw) {
                Ok(Some(a)) => a,
                Ok(None) => {
                    return refuse_text(
                        function,
                        ERR_ENTITY_NOT_FOUND,
                        unit_text::lane_delegate_part_of_missing(raw, &unit),
                    )
                }
                Err(d) => return d,
            };
            if resolved != old_rec.value(b"handed_from") {
                return refuse_text(
                    function,
                    ERR_INVALID_TRANSITION,
                    unit_text::lane_delegate_handed_never(),
                );
            }
        }
        if let Err(d) = find_wait_on_lane(data, &unit, &lane, false, function, act) {
            return d;
        }
    } else if existing.is_some() {
        return refuse_text(
            function,
            ERR_ENTITY_EXISTS,
            unit_text::lane_delegate_exists(&lane, &unit),
        );
    }

    // The scope handed from: named, filled from the one scope in hand, or the unit when none.
    let handed_from: Vec<u8>;
    if replace {
        let stored = existing
            .as_ref()
            .map(|(_, r)| r.value(b"handed_from"))
            .unwrap_or_default();
        handed_from = if stored.is_empty() {
            unit_address(&unit)
        } else {
            stored
        };
    } else if let Some(raw) = part_of_raw.as_deref() {
        handed_from = match handed_resolve(&ctx, &unit, function, raw) {
            Ok(Some(a)) => a,
            Ok(None) => {
                return refuse_text(
                    function,
                    ERR_ENTITY_NOT_FOUND,
                    unit_text::lane_delegate_part_of_missing(raw, &unit),
                )
            }
            Err(d) => return d,
        };
    } else {
        match in_hand(&ctx.scopes) {
            InHand::None => {
                handed_from = unit_address(&unit);
            }
            InHand::One(name) => {
                handed_from = scope_address(&unit, &name);
            }
            InHand::Several(names) => {
                if job.has_flag(ALIAS_FILL_UNIT_FLAG) {
                    handed_from = unit_address(&unit);
                } else {
                    return refuse_text(
                        function,
                        ERR_INVALID_TRANSITION,
                        unit_text::side_by_side(act, &names, unit_text::LANE_PART_OF_NEXT.to_vec()),
                    );
                }
            }
        }
    }

    let mut refs: Vec<Vec<u8>> = Vec::new();
    let mut tasks: Vec<Vec<u8>> = Vec::new();
    let mut decisions: Vec<Vec<u8>> = Vec::new();
    for f in &job.flags {
        let Some(v) = f.value.as_deref() else {
            continue;
        };
        if f.name == b"ref" {
            let canon =
                match check_address_ref(data, v, function, act, b"--ref", unit_text::NEXT_REF) {
                    Ok(c) => c,
                    Err(d) => return d,
                };
            refs.push(canon);
        } else if f.name == b"task" {
            let canon =
                match check_address_ref(data, v, function, act, b"--task", unit_text::NEXT_TASK) {
                    Ok(c) => c,
                    Err(d) => return d,
                };
            tasks.push(canon);
        } else if f.name == b"decision" {
            let canon = match check_address_ref(
                data,
                v,
                function,
                act,
                b"--decision",
                unit_text::NEXT_DECISION,
            ) {
                Ok(c) => c,
                Err(d) => return d,
            };
            decisions.push(canon);
        }
    }
    let facts: Vec<Vec<u8>> = multi_flag(job, b"fact")
        .into_iter()
        .map(<[u8]>::to_vec)
        .collect();

    let lane_decl = match need_decl(data, b"unit", &[b"unit", b"lane"], function, act) {
        Ok(d) => d,
        Err(d) => return d,
    };
    let wait_decl = if replace {
        None
    } else {
        match need_decl(data, b"unit", &[b"unit", b"wait"], function, act) {
            Ok(d) => Some(d),
            Err(d) => return d,
        }
    };
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let now = job.now.as_slice();
    let today = job.today.as_slice();

    let mut lines: Vec<BriefLine> = vec![
        BriefLine {
            key: b"goal".to_vec(),
            value: goal,
        },
        BriefLine {
            key: b"branch".to_vec(),
            value: branch,
        },
        BriefLine {
            key: b"writes".to_vec(),
            value: writes,
        },
    ];
    if let Some(r) = rhythm_raw {
        lines.push(BriefLine {
            key: b"rhythm".to_vec(),
            value: r,
        });
    }
    for t in tasks {
        lines.push(BriefLine {
            key: b"task".to_vec(),
            value: t,
        });
    }
    for d in decisions {
        lines.push(BriefLine {
            key: b"decision".to_vec(),
            value: d,
        });
    }
    for r in refs {
        lines.push(BriefLine {
            key: b"ref".to_vec(),
            value: r,
        });
    }
    for s in scopes {
        lines.push(BriefLine {
            key: b"scope".to_vec(),
            value: s,
        });
    }
    for f in facts {
        lines.push(BriefLine {
            key: b"fact".to_vec(),
            value: f,
        });
    }
    if let Some(s) = substrate {
        lines.push(BriefLine {
            key: b"substrate".to_vec(),
            value: s,
        });
    }
    lines.push(BriefLine {
        key: b"boundary".to_vec(),
        value: unit_text::lane_boundary(&unit, &lane),
    });
    lines.push(BriefLine {
        key: b"boot".to_vec(),
        value: unit_text::lane_boot(&unit, &lane),
    });
    lines.push(BriefLine {
        key: b"journal".to_vec(),
        value: unit_text::lane_journal(&unit, &lane),
    });
    lines.push(BriefLine {
        key: b"report".to_vec(),
        value: unit_text::lane_report(&unit, &lane),
    });
    for r in report_vals {
        lines.push(BriefLine {
            key: b"report".to_vec(),
            value: r,
        });
    }
    if !sections
        .iter()
        .any(|s| s.as_slice() == unit_text::LANE_FIXED_REPORT_NAME)
    {
        lines.push(BriefLine {
            key: b"report".to_vec(),
            value: unit_text::LANE_FIXED_REPORT_SECTION.to_vec(),
        });
    }
    let brief_body = emit_brief(&lines);

    let lane_key = lane_key_of(&unit, &lane);
    let mut actions = vec![Action::Block(b"brief".to_vec(), brief_body)];
    if !replace {
        actions.push(Action::Set(b"handed_from".to_vec(), handed_from.clone()));
    }
    let (old_bytes, old_rec) = match existing.as_ref() {
        Some((b, r)) => (Some(b.as_slice()), Some(r)),
        None => (None, None),
    };
    let old_refs = match old_rec {
        Some(r) => builtin_refs(r, &lane_decl),
        None => Vec::new(),
    };
    let lb = PlanBase {
        function,
        module: b"unit",
        decl: &lane_decl,
        record_name: &lane_key,
        old: old_bytes,
        unit: &unit,
        scope: Some(&lane_key),
        now,
        today,
        caller: &job.caller,
    };
    let mut plans = Vec::new();
    match plan_fields(data, &lb, &actions, old_refs, None, None, Some(b"brief")) {
        Ok(p) => plans.push(p),
        Err(d) => return d,
    }

    // A lane delegated from a waiting scope turns that scope in hand in the same write.
    let turned_scope: Option<Vec<u8>> = if replace {
        None
    } else {
        ctx.scopes
            .iter()
            .find(|s| {
                scope_address(&unit, &s.name) == handed_from && s.rec.value(b"status") == b"waiting"
            })
            .map(|s| s.name.clone())
    };
    if let Some(parent) = &turned_scope {
        let Some(prec) = find_scope(&ctx.scopes, parent) else {
            return refuse_text(
                function,
                ERR_ENTITY_NOT_FOUND,
                unit_text::scope_missing(act, parent, &unit, true),
            );
        };
        let refs = builtin_refs(&prec.rec, &ctx.scope_decl);
        let sb = PlanBase {
            function,
            module: b"unit",
            decl: &ctx.scope_decl,
            record_name: &prec.key,
            old: Some(&prec.bytes),
            unit: &unit,
            scope: Some(&prec.key),
            now,
            today,
            caller: &job.caller,
        };
        let pactions = vec![Action::Set(b"status".to_vec(), b"in_hand".to_vec())];
        match plan_fields(data, &sb, &pactions, refs, None, None, None) {
            Ok(p) => plans.push(p),
            Err(d) => return d,
        }
    }

    if !replace {
        let Some(wait_decl) = wait_decl.as_ref() else {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::lane_delegate_missing(b"goal", unit_text::lane_flag_purpose(b"goal")),
            );
        };
        let (_, wait_key) = match mint_generated(data, &unit, b"wait", b'w', function, act) {
            Ok(v) => v,
            Err(d) => return d,
        };
        let mut wait_actions = vec![
            Action::Set(b"on".to_vec(), b"lane".to_vec()),
            Action::Set(b"for".to_vec(), job.flag(b"goal").unwrap_or(b"").to_vec()),
            Action::Set(b"status".to_vec(), b"open".to_vec()),
            Action::Set(b"child".to_vec(), lane_child(&unit, &lane)),
        ];
        if handed_from != unit_address(&unit) {
            wait_actions.push(Action::Add(b"about".to_vec(), handed_from.clone()));
        }
        let wb = PlanBase {
            function,
            module: b"unit",
            decl: wait_decl,
            record_name: &wait_key,
            old: None,
            unit: &unit,
            scope: Some(&wait_key),
            now,
            today,
            caller: &job.caller,
        };
        match plan_fields_unwalked(data, &wb, &wait_actions, Vec::new()) {
            Ok(p) => plans.push(p),
            Err(d) => return d,
        }
    }

    match crate::unit_records::scope::stamp_plan(
        data,
        &ctx,
        &stamp,
        function,
        now,
        today,
        &job.caller,
    ) {
        Ok(Some(p)) => plans.push(p),
        Ok(None) => {}
        Err(d) => return d,
    }
    let hooks = match &turned_scope {
        Some(name) => vec![hook_scope_in_hand(&unit, name)],
        None => Vec::new(),
    };
    done(plans, hooks)
}

/// Answer `ctx unit lane delegate` after its landing.
pub fn answer_lane_delegate(
    job: &RecordJob,
    data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let function = Function::RecordLaneDelegate;
    let act: &[u8] = unit_text::ACT_LANE_DELEGATE;
    let unit = record_unit_op(job, function, act).ok()?;
    let lane = lane_operand(job, function, act).ok()?;
    let lane_key = lane_key_of(&unit, &lane);
    let stored = plan
        .put(&crate::contract::Key::new(lane_key.clone()))
        .map(<[u8]>::to_vec)
        .or_else(|| data_bytes(data, &lane_key))?;
    let rec = crate::store_text::parse(&stored).ok()?;
    let brief_lines = rec
        .field(b"brief")
        .filter(|f| f.shape == crate::store_text::Shape::Block)
        .and_then(|f| parse_brief(&f.body).ok())
        .unwrap_or_default();
    let goal = brief_lines
        .iter()
        .find(|l| l.key == b"goal")
        .map(|l| l.value.clone())
        .unwrap_or_default();
    let sections = brief_report_sections(&brief_lines);
    let handed_from = rec.value(b"handed_from");
    let display = handed_display(&handed_from, &unit);
    let replace = job.has_flag(b"replace");
    let filled: Option<&[u8]> = if !replace && !job.has_flag(b"part-of") {
        if handed_from == unit_address(&unit) {
            let several = need_unit_ctx(data, &unit, function, act)
                .ok()
                .is_some_and(|ctx| matches!(in_hand(&ctx.scopes), InHand::Several(_)));
            if several && job.has_flag(ALIAS_FILL_UNIT_FLAG) {
                Some(unit_text::FILLED_SIDE_BY_SIDE)
            } else {
                Some(unit_text::FILLED_NO_SCOPE)
            }
        } else {
            Some(unit_text::LANE_FILLED_SCOPE)
        }
    } else {
        None
    };
    let wait_id: Option<Vec<u8>> = if replace {
        find_wait_on_lane(data, &unit, &lane, false, function, act)
            .ok()
            .flatten()
            .map(|w| w.id)
    } else {
        let keys = prefix_keys(data, &wait_prefix(&unit));
        let n = max_generated(&keys, b'w');
        let mut id = b"w".to_vec();
        id.extend_from_slice(n.to_string().as_bytes());
        Some(id)
    };
    let gate = crate::unit_records::scope::stamp_gate(job, data, Function::RecordLaneDelegate, act)
        .ok()?;
    let out = unit_text::lane_delegate_answer(
        &unit,
        &lane,
        &display,
        filled,
        &goal,
        &sections,
        wait_id.as_deref(),
        gate.as_deref(),
    );
    Some(record_answer(function, out, Vec::new()))
}

// ---------------------------------------------------------------- record

/// Decide `ctx unit lane record`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_lane_record(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordLaneRecord;
    let act: &[u8] = unit_text::ACT_LANE_RECORD;
    let unit = match record_unit_op(job, function, act) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let lane = match lane_operand(job, function, act) {
        Ok(l) => l,
        Err(d) => return d,
    };
    if let Err(d) = check_flag_values(job, function, act) {
        return d;
    }
    let Some(what) = job.flag(b"what").filter(|v| !v.is_empty()) else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::lane_record_no_what(),
        );
    };
    let ctx = match need_unit_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    if crate::unit_records::scope::is_closed(&ctx) {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::closed_unit(&unit),
        );
    }
    if let Ok(None) = lane_record_of(data, &unit, &lane, function, act) {
        return refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            unit_text::lane_missing(act, &lane, &unit),
        );
    } else if let Err(d) = lane_record_of(data, &unit, &lane, function, act) {
        return d;
    }
    let journal_decl = match need_decl(
        data,
        b"unit",
        &[b"unit", b"lane", b"journal"],
        function,
        act,
    ) {
        Ok(d) => d,
        Err(d) => return d,
    };
    let keys = match need_prefix(data, &journal_prefix(&unit, &lane), function, act) {
        Ok(k) => k,
        Err(d) => return d,
    };
    let existing = existing_slugs(&keys);
    let slug: Vec<u8> = if let Some(raw) = job.flag(b"slug").filter(|v| !v.is_empty()) {
        if !crate::contract::ident_valid(raw) {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::lane_record_bad_slug(raw),
            );
        }
        if existing.iter().any(|s| s == raw) {
            return refuse_text(
                function,
                ERR_ENTITY_EXISTS,
                unit_text::lane_record_slug_exists(raw, &lane),
            );
        }
        raw.to_vec()
    } else {
        let epoch = epoch_from_now(job.now.as_slice()).unwrap_or(0);
        mint_slug(&existing, job.today.as_slice(), epoch)
    };
    let thread = job.flag(b"thread").filter(|v| !v.is_empty());
    let mut refs: Vec<Vec<u8>> = Vec::new();
    for f in &job.flags {
        if f.name != b"ref" {
            continue;
        }
        let Some(v) = f.value.as_deref() else {
            continue;
        };
        let canon = match check_address_ref(data, v, function, act, b"--ref", unit_text::NEXT_REF) {
            Ok(c) => c,
            Err(d) => return d,
        };
        refs.push(canon);
    }
    let now = job.now.as_slice();
    let today = job.today.as_slice();
    let journal_key = record_name(&[&unit, b"lane", &lane, b"journal", &slug]);
    let mut actions = vec![
        Action::Set(b"what".to_vec(), what.to_vec()),
        Action::Set(b"date".to_vec(), today.to_vec()),
    ];
    if let Some(t) = thread {
        actions.push(Action::Set(b"thread".to_vec(), t.to_vec()));
    }
    let b = PlanBase {
        function,
        module: b"unit",
        decl: &journal_decl,
        record_name: &journal_key,
        old: None,
        unit: &unit,
        scope: Some(&journal_key),
        now,
        today,
        caller: &job.caller,
    };
    let mut plans = Vec::new();
    match plan_fields(data, &b, &actions, refs, None, None, None) {
        Ok(p) => plans.push(p),
        Err(d) => return d,
    }
    done(plans, Vec::new())
}

/// Answer `ctx unit lane record` after its landing.
pub fn answer_lane_record(
    job: &RecordJob,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let function = Function::RecordLaneRecord;
    let act: &[u8] = unit_text::ACT_LANE_RECORD;
    let unit = record_unit_op(job, function, act).ok()?;
    let lane = lane_operand(job, function, act).ok()?;
    let slug: Vec<u8> = if let Some(raw) = job.flag(b"slug").filter(|v| !v.is_empty()) {
        raw.to_vec()
    } else {
        let keys = prefix_keys(data, &journal_prefix(&unit, &lane));
        let existing = existing_slugs(&keys);
        let epoch = epoch_from_now(job.now.as_slice()).unwrap_or(0);
        mint_slug(&existing, job.today.as_slice(), epoch)
    };
    let out = unit_text::lane_record_answer(&unit, &lane, &slug);
    Some(record_answer(function, out, Vec::new()))
}

// ---------------------------------------------------------------- report

/// Decide `ctx unit lane report`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_lane_report(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordLaneReport;
    let act: &[u8] = unit_text::ACT_LANE_REPORT;
    let unit = match record_unit_op(job, function, act) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let lane = match lane_operand(job, function, act) {
        Ok(l) => l,
        Err(d) => return d,
    };
    let ctx = match need_unit_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    if crate::unit_records::scope::is_closed(&ctx) {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::closed_unit(&unit),
        );
    }
    let existing = match lane_record_of(data, &unit, &lane, function, act) {
        Ok(Some(v)) => v,
        Ok(None) => {
            return refuse_text(
                function,
                ERR_ENTITY_NOT_FOUND,
                unit_text::lane_missing(act, &lane, &unit),
            );
        }
        Err(d) => return d,
    };
    let (lane_bytes, lane_rec) = existing;
    let body = job.stdin.as_slice();
    if body.iter().all(u8::is_ascii_whitespace) {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::lane_report_empty(&unit, &lane),
        );
    }
    let sections = parse_report_body(body);
    let brief_sections = stored_brief_sections(&lane_rec);
    let missing = missing_sections(&sections, &brief_sections);
    if !missing.is_empty() {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::lane_report_lacks(&missing, &brief_sections, &unit, &lane),
        );
    }
    let lane_decl = match need_decl(data, b"unit", &[b"unit", b"lane"], function, act) {
        Ok(d) => d,
        Err(d) => return d,
    };
    let wait_decl = match need_decl(data, b"unit", &[b"unit", b"wait"], function, act) {
        Ok(d) => Some(d),
        Err(d) => return d,
    };
    let now = job.now.as_slice();
    let today = job.today.as_slice();
    let lane_key = lane_key_of(&unit, &lane);
    let actions = vec![Action::Block(b"report".to_vec(), emit_report(&sections))];
    let old_refs = builtin_refs(&lane_rec, &lane_decl);
    let lb = PlanBase {
        function,
        module: b"unit",
        decl: &lane_decl,
        record_name: &lane_key,
        old: Some(&lane_bytes),
        unit: &unit,
        scope: Some(&lane_key),
        now,
        today,
        caller: &job.caller,
    };
    let mut plans = Vec::new();
    match plan_fields(data, &lb, &actions, old_refs, None, None, Some(b"report")) {
        Ok(p) => plans.push(p),
        Err(d) => return d,
    }
    let wait_found = match find_wait_on_lane(data, &unit, &lane, true, function, act) {
        Ok(w) => w,
        Err(d) => return d,
    };
    if let Some(w) = wait_found {
        let Some(wait_decl) = wait_decl.as_ref() else {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::lane_report_empty(&unit, &lane),
            );
        };
        let names: Vec<Vec<u8>> = sections.iter().map(|s| s.name.clone()).collect();
        let wait_actions = vec![
            Action::Set(b"status".to_vec(), b"arrived".to_vec()),
            Action::Set(b"what".to_vec(), unit_text::lane_report_what(&lane, &names)),
            Action::Set(b"read_at".to_vec(), report_address(&unit, &lane)),
        ];
        let wb = PlanBase {
            function,
            module: b"unit",
            decl: wait_decl,
            record_name: &w.key,
            old: Some(&w.bytes),
            unit: &unit,
            scope: Some(&w.key),
            now,
            today,
            caller: &job.caller,
        };
        match plan_fields_unwalked(data, &wb, &wait_actions, Vec::new()) {
            Ok(p) => plans.push(p),
            Err(d) => return d,
        }
    }
    done(plans, Vec::new())
}

/// Answer `ctx unit lane report` after its landing.
pub fn answer_lane_report(
    job: &RecordJob,
    data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let function = Function::RecordLaneReport;
    let act: &[u8] = unit_text::ACT_LANE_REPORT;
    let unit = record_unit_op(job, function, act).ok()?;
    let lane = lane_operand(job, function, act).ok()?;
    let lane_key = lane_key_of(&unit, &lane);
    let old_bytes = data_bytes(data, &lane_key);
    let new_bytes = plan
        .put(&crate::contract::Key::new(lane_key.clone()))
        .map(<[u8]>::to_vec);
    let wrote = match (&new_bytes, &old_bytes) {
        (Some(new), Some(old)) => new != old,
        (Some(_), None) => true,
        (None, _) => false,
    };
    let stored = new_bytes.or(old_bytes.clone())?;
    let rec = crate::store_text::parse(&stored).ok()?;
    let sections = rec
        .field(b"report")
        .filter(|f| f.shape == crate::store_text::Shape::Block)
        .and_then(|f| crate::unit_records::parse_report(&f.body).ok())
        .unwrap_or_default();
    let names: Vec<Vec<u8>> = sections.iter().map(|s| s.name.clone()).collect();
    let arrived = find_wait_on_lane(data, &unit, &lane, true, function, act)
        .ok()
        .flatten()
        .map(|w| w.id);
    let old_had_report = old_bytes
        .as_deref()
        .and_then(|b| crate::store_text::parse(b).ok())
        .and_then(|r| r.field(b"report").map(|f| !f.body.is_empty()))
        .unwrap_or(false);
    let after = if wrote && old_had_report {
        unit_text::ReportAfter::Replaced
    } else if !wrote && old_had_report {
        unit_text::ReportAfter::Unchanged
    } else {
        unit_text::ReportAfter::None
    };
    let handed_from = rec.value(b"handed_from");
    let about = handed_about(&handed_from, &unit);
    let out = unit_text::lane_report_answer(
        &unit,
        &lane,
        &names,
        job.stdin.len(),
        arrived.as_deref(),
        after,
        &about,
    );
    Some(record_answer(function, out, Vec::new()))
}
