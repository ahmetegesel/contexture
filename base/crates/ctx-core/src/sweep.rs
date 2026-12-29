//! ctx unit migrate --sweep: the segments one plan call names, each segment's sweep as a plan
//! whose one upkeep call the loop carries after the landing, and the both-roots guard a dry run
//! answers with. The declaration guard's reading stays at the command line's edge and arrives
//! here as data; nothing here reads a file, the clock, the environment, or a stream, and nothing
//! starts a program.

use crate::contract::{
    ident_valid, Answer, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing, ListAnswer,
    Plan, ReadCall, Refusal, RefusalKind, SweepSegment, Upkeep, UpkeepAnswer, ERR_ENTITY_EXISTS,
    ERR_ENTITY_NOT_FOUND, ERR_STORAGE_WRITE,
};
use crate::job::{SweepCall, SweepGuard, SweepPlan};
use crate::store_rule::key::reserved_area;

/// The declaration guard's refusal, before any storage call.
fn undeclared() -> Refusal {
    Refusal::new(
        Function::UnitSweep,
        crate::contract::ERR_INVALID_ARGUMENT,
        RefusalKind::SweepUndeclared,
    )
}

/// The state key the named-unit check reads, as today's held read it.
fn state_key(unit: &[u8]) -> Key {
    let mut k = unit.to_vec();
    k.extend_from_slice(b"/state");
    Key::new(k)
}

/// One unit's absence, as today's line named it.
fn not_found(unit: &[u8]) -> Refusal {
    Refusal::new(
        Function::UnitSweep,
        ERR_ENTITY_NOT_FOUND,
        RefusalKind::UnitNotFound {
            unit: unit.to_vec(),
        },
    )
}

/// The segments a listing derives: the first key segment of each key in the listing order, a
/// unit when the key list names it, the top of the roots last.
fn segments_of(keys: &[Vec<u8>], units: &[Vec<u8>]) -> Vec<SweepSegment> {
    let mut out: Vec<SweepSegment> = Vec::new();
    for k in keys {
        let Some(sl) = k.iter().position(|&c| c == b'/') else {
            continue;
        };
        let seg = &k[..sl];
        if out.iter().any(
            |s| matches!(s, SweepSegment::Unit(u) | SweepSegment::Prefix(u) if u.as_slice() == seg),
        ) {
            continue;
        }
        if units.iter().any(|u| u.as_slice() == seg) {
            out.push(SweepSegment::Unit(seg.to_vec()));
        } else {
            out.push(SweepSegment::Prefix(seg.to_vec()));
        }
    }
    out.push(SweepSegment::Top);
    out
}

/// The units a listing names: every key that is one unit's state exactly.
fn units_of(keys: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut units: Vec<Vec<u8>> = Vec::new();
    for k in keys {
        if let Some(u) = k.strip_suffix(b"/state") {
            if !u.contains(&b'/') {
                units.push(u.to_vec());
            }
        }
    }
    units
}

/// Whether a unit-namespace key names a declared record: a bare unit, or a unit's scope, note,
/// wait, finding, entry, lane, or lane journal entry. The reserved areas and every other key
/// shape are not declared records.
pub fn unit_record_key(key: &[u8]) -> bool {
    if reserved_area(key).is_some() {
        return false;
    }
    let segs: Vec<&[u8]> = key.split(|&c| c == b'/').collect();
    if segs.iter().any(|s| s.is_empty() || !ident_valid(s)) {
        return false;
    }
    matches!(
        segs.as_slice(),
        [_] | [
            _,
            b"scope" | b"note" | b"wait" | b"finding" | b"entry" | b"lane",
            _
        ] | [_, b"lane", _, b"journal", _]
    )
}

/// The measure of the records beyond the declared records in a listing: their count and their
/// bytes from the parallel sizes, skipping the reserved areas. The same measure the sweep names.
pub fn record_leftover_totals(keys: &[Vec<u8>], sizes: &[usize]) -> (usize, usize) {
    let mut count = 0usize;
    let mut bytes = 0usize;
    for (i, key) in keys.iter().enumerate() {
        if reserved_area(key).is_some() || unit_record_key(key) {
            continue;
        }
        count += 1;
        bytes += sizes.get(i).copied().unwrap_or(0);
    }
    (count, bytes)
}

/// The keys beyond the declared records in the unit namespace, in listing order, skipping the
/// reserved areas; scoped to one unit when given, every unit otherwise.
pub fn record_leftover_keys(keys: &[Vec<u8>], unit: Option<&[u8]>) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for key in keys {
        if reserved_area(key).is_some() || unit_record_key(key) {
            continue;
        }
        if let Some(u) = unit {
            let inside =
                key.as_slice() == u || (key.starts_with(u) && key.get(u.len()) == Some(&b'/'));
            if !inside {
                continue;
            }
        }
        out.push(key.clone());
    }
    out
}

/// The sweep segments a record-shaped unit namespace listing derives: every first key segment in
/// listing order, a bare unit key labelled a unit and any other top segment a prefix, the top of
/// the roots last.
pub fn record_segments(keys: &[Vec<u8>]) -> Vec<SweepSegment> {
    let mut out: Vec<SweepSegment> = Vec::new();
    for key in keys {
        // Doubled check: the reserved areas are skipped here and again in record_segment_targets
        // (with record_segment_folders); this skip is guarded by
        // record_sweep_predicate_lists_leftovers_and_skips_records_and_reserved_areas, the other by
        // record_segment_targets_reads_no_declaration_or_trace_and_defaults_a_missing_size_to_zero.
        if reserved_area(key).is_some() {
            continue;
        }
        let top: &[u8] = match key.iter().position(|&c| c == b'/') {
            Some(at) => &key[..at],
            None => key.as_slice(),
        };
        if top.is_empty() {
            continue;
        }
        if out.iter().any(
            |s| matches!(s, SweepSegment::Unit(u) | SweepSegment::Prefix(u) if u.as_slice() == top),
        ) {
            continue;
        }
        let bare = ident_valid(top) && keys.iter().any(|k| k.as_slice() == top);
        if bare {
            out.push(SweepSegment::Unit(top.to_vec()));
        } else {
            out.push(SweepSegment::Prefix(top.to_vec()));
        }
    }
    out.push(SweepSegment::Top);
    out
}

/// One segment's records of no declared container: their keys, their bytes, and the folders
/// their removal leaves empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordSegment {
    pub keys: Vec<Vec<u8>>,
    pub bytes: usize,
    pub folders: usize,
}

/// Whether a listed key lies in one sweep segment's scope.
fn segment_scope(segment: &SweepSegment, key: &[u8]) -> bool {
    match segment {
        SweepSegment::Unit(name) | SweepSegment::Prefix(name) => {
            key == name.as_slice() || (key.starts_with(name) && key.get(name.len()) == Some(&b'/'))
        }
        SweepSegment::Top => !key.contains(&b'/'),
    }
}

/// The candidate folders a segment's records of no declared container could leave empty, in the
/// order their keys are met: every proper segment prefix of a target key with no declared record
/// beneath it.
pub fn record_segment_folders(keys: &[Vec<u8>], segment: &SweepSegment) -> Vec<Vec<u8>> {
    let mut dirs: Vec<Vec<u8>> = Vec::new();
    for key in keys {
        // The same doubled reserved-area skip as record_segment_targets (and record_segments);
        // this skip is guarded by
        // record_segment_targets_reads_no_declaration_or_trace_and_defaults_a_missing_size_to_zero.
        if reserved_area(key).is_some() || unit_record_key(key) || !segment_scope(segment, key) {
            continue;
        }
        // the directories of the record file <key>.md: every proper segment prefix of the key
        let mut at = 0usize;
        for seg in key.split(|&c| c == b'/') {
            if at + seg.len() == key.len() {
                break; // the last segment is the file's name
            }
            at += seg.len() + 1;
            let dir = key[..at - 1].to_vec();
            if !dirs.iter().any(|d| d == &dir) {
                dirs.push(dir);
            }
        }
    }
    dirs.into_iter()
        .filter(|dir| {
            !keys.iter().any(|key| {
                unit_record_key(key)
                    && key.as_slice().starts_with(dir.as_slice())
                    && key.get(dir.len()) == Some(&b'/')
            })
        })
        .collect()
}

/// The records of no declared container in one segment from a namespace listing: every admitted
/// key whose shape names no declared record container, its bytes from the parallel sizes asked
/// in listing order, and the count of candidate folders their removal could empty. A folder
/// holding a declared record beneath it is never a candidate, and the reserved declaration and
/// trace areas are skipped.
pub fn record_segment_targets(
    keys: &[Vec<u8>],
    sizes: &[usize],
    segment: &SweepSegment,
) -> RecordSegment {
    let mut out_keys = Vec::new();
    let mut bytes = 0usize;
    for (i, key) in keys.iter().enumerate() {
        // Doubled check: record_segments skips the reserved areas again; this skip (with
        // record_segment_folders') is guarded by
        // record_segment_targets_reads_no_declaration_or_trace_and_defaults_a_missing_size_to_zero,
        // record_segments' by record_sweep_predicate_lists_leftovers_and_skips_records_and_reserved_areas.
        if reserved_area(key).is_some() || unit_record_key(key) || !segment_scope(segment, key) {
            continue;
        }
        out_keys.push(key.clone());
        bytes += sizes.get(i).copied().unwrap_or(0);
    }
    let folders = record_segment_folders(keys, segment).len();
    RecordSegment {
        keys: out_keys,
        bytes,
        folders,
    }
}

/// The named units once each, in the order first named: a unit named twice is swept and counted
/// once.
fn unique_units(units: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    for u in units {
        if !out.iter().any(|v| v == u) {
            out.push(u.clone());
        }
    }
    out
}

/// The plan call's segments: the two listings' keys derive them, or the listing's own failure.
/// On a record-shaped namespace the listing's keys are the records, named units are bare record
/// keys, and one listing derives every segment.
fn plan_segments(job: &SweepPlan, data: &Data) -> Result<Vec<SweepSegment>, Box<Refusal>> {
    if job.all {
        let listing = Key::new(Vec::new());
        let keys = match data.prefix_at(&listing, 0) {
            Some(ListAnswer::Keys(keys)) => keys,
            Some(ListAnswer::Failed(f)) => {
                return Err(Box::new(Refusal::unreadable(
                    Function::UnitSweep,
                    ReadCall::List,
                    f.clone(),
                )))
            }
            None => return Err(Box::new(listing_missing())),
        };
        if job.record {
            return Ok(record_segments(keys));
        }
        let second = match data.prefix_at(&listing, 1) {
            Some(ListAnswer::Keys(keys)) => keys,
            Some(ListAnswer::Failed(f)) => {
                return Err(Box::new(Refusal::unreadable(
                    Function::UnitSweep,
                    ReadCall::List,
                    f.clone(),
                )))
            }
            None => return Err(Box::new(listing_missing())),
        };
        return Ok(segments_of(keys, &units_of(second)));
    }
    let mut segments = Vec::new();
    for unit in &unique_units(&job.units) {
        let key = held_key(job, unit);
        match data.group(std::slice::from_ref(&key)) {
            Some(GroupAnswer::Keys(values)) => {
                if values.first().is_none_or(Option::is_none) {
                    return Err(Box::new(not_found(unit)));
                }
            }
            Some(GroupAnswer::Failed(f)) => {
                return Err(Box::new(Refusal::unreadable(
                    Function::UnitSweep,
                    ReadCall::Get,
                    f.clone(),
                )))
            }
            None => {
                return Err(Box::new(Refusal::unreadable(
                    Function::UnitSweep,
                    ReadCall::Get,
                    crate::contract::ReadFailed {
                        code: 2,
                        line: Vec::new(),
                    },
                )))
            }
        }
        segments.push(SweepSegment::Unit(unit.clone()));
    }
    Ok(segments)
}

/// The key that holds a unit at the drawer's shape: the old state document, or on a
/// record-shaped namespace the unit's own record key.
fn held_key(job: &SweepPlan, unit: &[u8]) -> Key {
    if job.record {
        Key::new(unit.to_vec())
    } else {
        state_key(unit)
    }
}

/// The listing read that a plan's data never carried, as a fixed read refusal.
fn listing_missing() -> Refusal {
    Refusal::unreadable(
        Function::UnitSweep,
        ReadCall::List,
        crate::contract::ReadFailed {
            code: 2,
            line: Vec::new(),
        },
    )
}

/// The plan call's decision: the declaration guard first, then each named unit's state read in
/// its argument order, then the two listings the whole namespace takes as today, each a round.
pub fn decide_sweep_plan(job: &SweepPlan, data: &Data) -> Decision {
    if !job.declared {
        return Decision::refused(undeclared());
    }
    if job.all {
        let listing = Key::new(Vec::new());
        match data.prefix_at(&listing, 0) {
            None => return Decision::Lacked(Lacked::Prefix { prefix: listing }),
            Some(ListAnswer::Failed(f)) => {
                return Decision::refused(Refusal::unreadable(
                    Function::UnitSweep,
                    ReadCall::List,
                    f.clone(),
                ))
            }
            Some(ListAnswer::Keys(_)) => {}
        }
        if !job.record {
            let listing = Key::new(Vec::new());
            match data.prefix_at(&listing, 1) {
                None => return Decision::Lacked(Lacked::Prefix { prefix: listing }),
                Some(ListAnswer::Failed(f)) => {
                    return Decision::refused(Refusal::unreadable(
                        Function::UnitSweep,
                        ReadCall::List,
                        f.clone(),
                    ))
                }
                Some(ListAnswer::Keys(_)) => {}
            }
        }
        return match plan_segments(job, data) {
            Ok(_) => Decision::Planned(Plan::read()),
            Err(r) => Decision::Refused(r),
        };
    }
    for unit in &unique_units(&job.units) {
        if !ident_valid(unit) {
            return Decision::refused(Refusal::new(
                Function::UnitSweep,
                crate::contract::ERR_INVALID_ARGUMENT,
                RefusalKind::MalformedUnit { unit: unit.clone() },
            ));
        }
        let key = held_key(job, unit);
        match data.group(std::slice::from_ref(&key)) {
            None => return Decision::Lacked(Lacked::Group { keys: vec![key] }),
            Some(GroupAnswer::Keys(values)) => {
                if values.first().is_none_or(Option::is_none) {
                    return Decision::refused(not_found(unit));
                }
            }
            Some(GroupAnswer::Failed(f)) => {
                return Decision::refused(Refusal::unreadable(
                    Function::UnitSweep,
                    ReadCall::Get,
                    f.clone(),
                ))
            }
        }
    }
    Decision::Planned(Plan::read())
}

/// The plan call's answer: the segments as data, read from the same asks the decision read.
pub fn answer_sweep_plan(
    job: &SweepPlan,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    Some(Answer::SweepPlanned {
        segments: plan_segments(job, data).ok()?,
    })
}

/// One sweep call's args, in today's order: the dry run's flag first, the delete form's, else the
/// backup's stamp; the segment's prefix or the loose top last.
fn call_args(job: &SweepCall) -> Vec<Vec<u8>> {
    let mut args: Vec<Vec<u8>> = Vec::new();
    if job.dry {
        args.push(b"--dry-run".to_vec());
    }
    if job.del {
        args.push(b"--delete".to_vec());
    }
    if !job.dry && !job.del && !job.stamp.is_empty() {
        let mut a = b"--stamp=".to_vec();
        a.extend_from_slice(&job.stamp);
        args.push(a);
    }
    match &job.segment {
        SweepSegment::Unit(name) | SweepSegment::Prefix(name) => {
            let mut a = b"--prefix=".to_vec();
            a.extend_from_slice(name);
            a.push(b'/');
            args.push(a);
        }
        SweepSegment::Top => args.push(b"--loose".to_vec()),
    }
    args
}

/// One segment's plan: no write and the one upkeep call the loop carries after the landing.
pub fn decide_sweep_call(job: &SweepCall) -> Decision {
    Decision::Planned(Plan {
        writes: Vec::new(),
        upkeep: Some(Upkeep::Sweep {
            args: call_args(job),
        }),
        hooks: Vec::new(),
    })
}

/// One segment's guard: the dry run the both-roots check reads, no stamp and no delete.
fn guard_args(segment: &SweepSegment) -> Vec<Vec<u8>> {
    let mut args: Vec<Vec<u8>> = vec![b"--dry-run".to_vec()];
    let name: &[u8] = match segment {
        SweepSegment::Unit(name) | SweepSegment::Prefix(name) => name,
        SweepSegment::Top => b"",
    };
    let mut a = b"--prefix=".to_vec();
    a.extend_from_slice(name);
    a.push(b'/');
    args.push(a);
    args
}

/// One segment's guard plan, its one dry-run upkeep call.
pub fn decide_sweep_guard(job: &SweepGuard) -> Decision {
    Decision::Planned(Plan {
        writes: Vec::new(),
        upkeep: Some(Upkeep::Sweep {
            args: guard_args(&job.segment),
        }),
        hooks: Vec::new(),
    })
}

/// The first line's message the way today's sweep read a driver's refusal: past its first
/// `: error: ` or the line whole.
fn first_line_msg(line: &[u8]) -> Vec<u8> {
    let first = line.split(|&c| c == b'\n').next().unwrap_or_default();
    match first.windows(9).position(|w| w == b": error: ") {
        Some(p) => first[p + 9..].to_vec(),
        None => first.to_vec(),
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

/// The both-roots guard's answer: `None` when the deprecated root was not walked, `Some(n)` when
/// it was, `n` the keys the current root holds too as the driver counts them.
fn shadowed(answer: &[u8]) -> Option<usize> {
    const START: &[u8] = b"\"fallback\":{\"state\":\"";
    let p = find(answer, START)?;
    let s = &answer[p + START.len()..];
    let q = s.iter().position(|&c| c == b'"')?;
    if &s[..q] != b"walked" {
        return None;
    }
    const KEY: &[u8] = b"\"shadowed_keys\":{\"count\":";
    let rest = &s[q..];
    let Some(k) = find(rest, KEY) else {
        return Some(0);
    };
    let n = &rest[k + KEY.len()..];
    let len = n.iter().take_while(|c| c.is_ascii_digit()).count();
    Some(
        std::str::from_utf8(&n[..len])
            .ok()
            .and_then(|t| t.parse().ok())
            .unwrap_or(0),
    )
}

/// A segment's keys held in both roots, with the count the driver named.
fn shadow_refusal(segment: &SweepSegment, namespace: &[u8], count: usize) -> Refusal {
    Refusal::new(
        Function::UnitSweep,
        ERR_ENTITY_EXISTS,
        RefusalKind::SweepShadowed {
            segment: segment.clone(),
            namespace: namespace.to_vec(),
            count,
        },
    )
}

/// A sweep call the driver refused: the segment, the call's code, and its first line's message.
fn failed_refusal(segment: &SweepSegment, upkeep: &UpkeepAnswer) -> Refusal {
    Refusal::new(
        Function::UnitSweep,
        ERR_STORAGE_WRITE,
        RefusalKind::SweepFailed {
            segment: segment.clone(),
            code: upkeep.code,
            line: first_line_msg(&upkeep.answer),
        },
    )
}

/// One segment's answer: the upkeep's bytes after the landing, the both-roots refusal when a dry
/// run's own answer walked the deprecated root and found the keys held too, or the driver's
/// refusal as the values the app prints the stopped line and the one line from.
pub fn answer_sweep_call(job: &SweepCall, plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() || plan.upkeep.is_none() {
        return None;
    }
    let upkeep = landing.upkeep.as_ref()?;
    if !upkeep.ok {
        return Some(Answer::SweepRefused {
            refusal: failed_refusal(&job.segment, upkeep),
        });
    }
    if job.dry {
        if let Some(n) = shadowed(&upkeep.answer) {
            if n > 0 {
                return Some(Answer::SweepRefused {
                    refusal: shadow_refusal(&job.segment, &job.namespace, n),
                });
            }
        }
    }
    Some(Answer::Swept {
        segment: job.segment.clone(),
        upkeep: upkeep.clone(),
    })
}

/// One segment's guard answer: walked or not, the shadow refusal when the guard found the keys
/// held too, and the driver's refusal when the call itself failed.
pub fn answer_sweep_guard(job: &SweepGuard, plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() || plan.upkeep.is_none() {
        return None;
    }
    let upkeep = landing.upkeep.as_ref()?;
    if !upkeep.ok {
        return Some(Answer::SweepRefused {
            refusal: failed_refusal(&job.segment, upkeep),
        });
    }
    match shadowed(&upkeep.answer) {
        Some(n) if n > 0 => Some(Answer::SweepRefused {
            refusal: shadow_refusal(&job.segment, &job.namespace, n),
        }),
        Some(_) => Some(Answer::SweepGuarded { walked: true }),
        None => Some(Answer::SweepGuarded { walked: false }),
    }
}
