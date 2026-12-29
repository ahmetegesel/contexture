//! The journal's write decided and answered: the entry's fields, its refs and closers, the
//! knowledge flag and the harvest rule, and the rhythm stamp asked of the rhythm's owner. Each
//! decision reads only the data handed to it and returns a lack, a refusal, or one plan of the
//! whole journal; each answer reads the plan's landed value. Nothing here reads a file, the
//! clock, the environment or a stream, and nothing starts a program.

use crate::contract::{
    ident_valid, Answer, Bytes, Data, Decision, Entry, EntryClosedState, EntryCloser, EntryItem,
    Field, Function, Lacked, Landing, Part, Plan, Refusal, RefusalKind, RhythmAnswer, RhythmGate,
    RhythmNext, Unit, Write, ERR_ENTITY_EXISTS, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
};
use crate::job::{Closers, EntryClosure, EntryList, EntryShow, RawCloser, Record, Refs, Rhythm};
use crate::model::{is_date, is_date_slug, item_text, Art, BlockKind, Closer, Item, Kind, State};
use crate::tasks::{
    address_lack, addresses_seen, append_item, fetch, gen_slug, known, need, oneline, open, parse,
    present_unit, refs_check, refs_read, unit_of, want_anchor,
};
use crate::text::q_join;

/// The six verdicts a closer takes, in today's order.
const VERDICTS: &[&[u8]] = &[
    b"done",
    b"superseded",
    b"dropped",
    b"folded",
    b"harvested",
    b"discarded",
];

/// The stamp grammar's gate: an uppercase letter, then uppercase letters, underscores, and plus.
fn gate_ok(g: &[u8]) -> bool {
    g.first().is_some_and(u8::is_ascii_uppercase)
        && g.iter()
            .all(|&c| c.is_ascii_uppercase() || c == b'_' || c == b'+')
}

/// One refusal of the record's own checks.
fn refuse(code: crate::contract::Code, kind: RefusalKind) -> Decision {
    Decision::refused(Refusal::new(Function::EntryRecord, code, kind))
}

/// The rhythm stamp's check: the value's shape, the owner's steps, the step and its gate, and the
/// next gate as data. The owner is asked by name in the core's own words; the loop reads.
pub(crate) fn gate_of(
    function: Function,
    value: &[u8],
    data: &Data,
) -> Result<RhythmGate, Decision> {
    let words: Vec<&[u8]> = value
        .split(|&c| matches!(c, b' ' | b'\t' | b'\n'))
        .filter(|w| !w.is_empty())
        .collect();
    if words.len() != 3 {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RhythmMalformed {
                value: value.to_vec(),
            },
        )));
    }
    let (name, step, gate) = (words[0], words[1], words[2]);
    if !ident_valid(name) {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RhythmNameMalformed {
                name: name.to_vec(),
            },
        )));
    }
    if step.is_empty() || !step.iter().all(u8::is_ascii_digit) || step.iter().all(|&c| c == b'0') {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RhythmStepMalformed {
                step: step.to_vec(),
            },
        )));
    }
    if !gate_ok(gate) {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RhythmGateMalformed {
                gate: gate.to_vec(),
            },
        )));
    }
    let answer = match data.rhythm(name) {
        Some(a) => a,
        None => {
            return Err(Decision::Lacked(Lacked::Rhythm {
                name: name.to_vec(),
            }))
        }
    };
    let (declared, steps) = match answer {
        Err(f) => {
            return Err(Decision::refused(Refusal::unreadable(
                function,
                f.call,
                f.failed.clone(),
            )))
        }
        Ok(RhythmAnswer::Missing) => {
            return Err(Decision::refused(Refusal::new(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::NoSuchRhythm {
                    name: name.to_vec(),
                },
            )))
        }
        Ok(RhythmAnswer::Steps { declared, steps }) => (declared, steps),
    };
    if declared != name {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RhythmDeclares {
                name: name.to_vec(),
                declared: declared.clone(),
            },
        )));
    }
    let want: u64 = String::from_utf8_lossy(step).parse().unwrap_or(0);
    let Some(at) = steps.iter().position(|s| s.step == want) else {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RhythmStepMissing {
                step: step.to_vec(),
                name: name.to_vec(),
            },
        )));
    };
    if steps[at].gate != gate {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RhythmStepGate {
                step: step.to_vec(),
                name: name.to_vec(),
                reads: steps[at].gate.clone(),
                gate: gate.to_vec(),
            },
        )));
    }
    let next = steps.get(at + 1).map(|s| RhythmNext {
        step: s.step,
        gate: s.gate.clone(),
        outcome: s.outcome.clone(),
    });
    Ok(RhythmGate {
        name: name.to_vec(),
        step: step.to_vec(),
        gate: gate.to_vec(),
        next,
    })
}

/// One payload list read where today's record read it: a malformed count or a gap refuses in
/// today's order.
fn payload_list(
    function: Function,
    key: &[u8],
    listed: &crate::job::Listed,
) -> Result<Vec<Bytes>, Decision> {
    if listed.count.is_empty() || !listed.count.iter().all(u8::is_ascii_digit) {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MalformedListCount { key: key.to_vec() },
        )));
    }
    let n: usize = String::from_utf8_lossy(&listed.count).parse().unwrap_or(0);
    let mut v = Vec::new();
    for i in 1..=n {
        match listed.items.get(i - 1) {
            Some(x) => v.push(x.clone()),
            None => {
                return Err(Decision::refused(Refusal::new(
                    function,
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::ListLacksElement {
                        key: key.to_vec(),
                        element: i,
                    },
                )))
            }
        }
    }
    Ok(v)
}

/// One closer's parts as today's record would read them from the payload.
struct Parts {
    kind: Bytes,
    targets: Vec<Bytes>,
    verdict: Option<Bytes>,
    reason: Option<Bytes>,
}

/// The kind rule, checked where today's record checked it: before the targets are read.
fn check_kind(function: Function, index: usize, kind: &[u8]) -> Result<(), Decision> {
    if kind != b"CLOSES" && kind != b"SUPERSEDES" {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::CloserKind { index },
        )));
    }
    Ok(())
}

/// The parts a data door's payload fields hold for one closer.
fn parts_of_payload(function: Function, index: usize, raw: &RawCloser) -> Result<Parts, Decision> {
    let kind = raw.kind.clone().unwrap_or_default();
    check_kind(function, index, &kind)?;
    let targets = match &raw.targets {
        None => Vec::new(),
        Some(listed) => {
            let key = q_join(&[b"closers.", index.to_string().as_bytes(), b".targets"]);
            payload_list(function, &key, listed)?
        }
    };
    Ok(Parts {
        kind,
        targets,
        verdict: raw.verdict.clone().filter(|v| !v.is_empty()),
        reason: raw.reason.clone().filter(|v| !v.is_empty()),
    })
}

/// The parts the command line's parsed closer holds.
fn parts_of_handed(c: &Closer) -> Parts {
    Parts {
        kind: c.kind.clone(),
        targets: c.targets.clone(),
        verdict: c.verdict.clone().filter(|v| !v.is_empty()),
        reason: c.reason.clone().filter(|v| !v.is_empty()),
    }
}

/// One closer's rules and its target checks, as today's record applied them.
fn check_closer(
    function: Function,
    index: usize,
    parts: &Parts,
    unit: &Unit,
    journal: &Art,
    finding_ref: bool,
) -> Result<Closer, Decision> {
    if parts.targets.is_empty() {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::CloserNoTarget { index },
        )));
    }
    if let Some(v) = &parts.verdict {
        if !VERDICTS.contains(&v.as_slice()) {
            return Err(Decision::refused(Refusal::new(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::CloserVerdict,
            )));
        }
    }
    if let Some(r) = &parts.reason {
        oneline(function, Field::Reason, r)?;
        if r.contains(&b'(') || r.contains(&b')') {
            return Err(Decision::refused(Refusal::new(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::CloserReasonParenthesis,
            )));
        }
    }
    if parts.verdict.is_some() && parts.reason.is_none() {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::CloserVerdictWithoutReason { index },
        )));
    }
    for t in &parts.targets {
        if !is_date_slug(t) {
            return Err(Decision::refused(Refusal::new(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::CloserTargetShape {
                    index,
                    target: t.clone(),
                },
            )));
        }
        if journal.held(t).is_none() {
            return Err(Decision::refused(Refusal::new(
                function,
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::CloserTargetMissing {
                    target: t.clone(),
                    unit: unit.as_bytes().to_vec(),
                },
            )));
        }
        let verdict = parts.verdict.as_deref();
        if verdict != Some(b"harvested") && verdict != Some(b"discarded") && journal.live_flag(t) {
            return Err(Decision::refused(Refusal::new(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::CloserFlagged {
                    target: t.clone(),
                    verdict: verdict.unwrap_or(b"none").to_vec(),
                },
            )));
        }
    }
    if parts.verdict.as_deref() == Some(b"harvested") && !finding_ref {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::HarvestRefMissing,
        )));
    }
    Ok(Closer {
        kind: parts.kind.clone(),
        targets: parts.targets.clone(),
        verdict: parts.verdict.clone(),
        reason: parts.reason.clone(),
        xt: None,
        line: 0,
    })
}

/// Every closer the job carries, in today's order of reads and rules.
fn closers_of(
    function: Function,
    job: &Record,
    unit: &Unit,
    journal: &Art,
    refs: &[Bytes],
) -> Result<Vec<Closer>, Decision> {
    let finding_ref = refs.iter().any(|r| {
        r.starts_with(b"unit#")
            && r.windows(9).any(|w| w == b"/finding/")
            && r.iter().filter(|&&c| c == b'/').count() == 2
    });
    match &job.closers {
        Closers::Handed(specs) => {
            let mut out = Vec::new();
            for (i, c) in specs.iter().enumerate() {
                let index = i + 1;
                let parts = parts_of_handed(c);
                check_kind(function, index, &parts.kind)?;
                out.push(check_closer(
                    function,
                    index,
                    &parts,
                    unit,
                    journal,
                    finding_ref,
                )?);
            }
            Ok(out)
        }
        Closers::Payload { count, closers } => {
            let n = match count {
                None => 0,
                Some(c) => {
                    if c.is_empty() || !c.iter().all(u8::is_ascii_digit) {
                        return Err(Decision::refused(Refusal::new(
                            function,
                            ERR_INVALID_ARGUMENT,
                            RefusalKind::MalformedClosersCount,
                        )));
                    }
                    String::from_utf8_lossy(c).parse().unwrap_or(0)
                }
            };
            let mut out = Vec::new();
            for i in 1..=n {
                let raw = closers.get(i - 1).cloned().unwrap_or_default();
                let parts = parts_of_payload(function, i, &raw)?;
                out.push(check_closer(
                    function,
                    i,
                    &parts,
                    unit,
                    journal,
                    finding_ref,
                )?);
            }
            Ok(out)
        }
    }
}

/// Every ref the job carries, read where today's record read it, shape-checked, and asked of its
/// owner.
fn refs_of(function: Function, job: &Record, data: &Data) -> Result<Vec<Bytes>, Decision> {
    let (listed, walk) = match job.refs.as_ref() {
        None => (Vec::new(), false),
        // the command line walked its refs through their owners before the call, as it always
        // did; its shaped values are handed in already checked
        Some(Refs::Handed(v)) => (v.clone(), false),
        // a module's own data door's payload list is read and, its addresses left unchecked by
        // the door's policy, asked as today's record answered them
        Some(Refs::Listed(l)) => (
            refs_read(function, b"refs", &Refs::Listed(l.clone()))?,
            true,
        ),
    };
    for r in &listed {
        oneline(function, Field::RefsElement, r)?;
    }
    refs_check(function, &listed)?;
    if walk {
        if let Some(d) = address_lack(data, &listed) {
            return Err(d);
        }
        addresses_seen(data, function, &listed)?;
    }
    Ok(listed)
}

// ---------------------------------------------------------------- decide

pub fn decide_record(job: &Record, data: &Data) -> Decision {
    let function = Function::EntryRecord;
    if let Err(d) = present_unit(&job.unit, function) {
        return d;
    }
    let unit = match unit_of(&job.unit, function) {
        Ok(u) => u,
        Err(d) => return d,
    };
    // the stamped rhythm is checked before any storage read, as the app checked it before the
    // record call it made
    if let Some(Rhythm::Stamped(value)) = &job.rhythm {
        if let Err(d) = gate_of(function, value, data) {
            return d;
        }
    }
    let arts = match fetch(data, &unit, &[Part::journal()], function) {
        Ok(a) => a,
        Err(d) => return d,
    };
    if let Err(d) = known(&arts.state, &unit, function) {
        return d;
    }
    if let Err(d) = open(&arts.state, &unit, function) {
        return d;
    }
    if let Err(d) = want_anchor(&arts.state, function) {
        return d;
    }
    // the given slug's own identifier rule and its held occurrence, where today's record checked
    // them, before the fields
    let given = match &job.slug {
        None => None,
        Some(s) => {
            if let Err(d) = oneline(function, Field::Slug, s) {
                return d;
            }
            if !ident_valid(s) {
                return refuse(
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::MalformedEntrySlug { slug: s.clone() },
                );
            }
            if arts.journal.held(s).is_some() {
                return refuse(
                    ERR_ENTITY_EXISTS,
                    RefusalKind::EntryExists {
                        slug: s.clone(),
                        unit: unit.as_bytes().to_vec(),
                    },
                );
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
    if let Some(g) = &job.group {
        if let Err(d) = oneline(function, Field::Group, g) {
            return d;
        }
    }
    if let Some(t) = &job.thread {
        if let Err(d) = oneline(function, Field::Thread, t) {
            return d;
        }
    }
    if let Some(r) = &job.rhythm {
        let value = match r {
            Rhythm::Stamped(v) | Rhythm::Stored(v) => v,
        };
        if let Err(d) = oneline(function, Field::Rhythm, value) {
            return d;
        }
    }
    let know = match job.knowledge.as_deref() {
        None | Some(b"false") => false,
        Some(b"true") => true,
        Some(_) => return refuse(ERR_INVALID_ARGUMENT, RefusalKind::KnowledgeValue),
    };
    // today's record read the refs list here: after the unit, its status and anchor, the given slug
    // and fields, and the knowledge value, and before the closers that read the harvest ref
    let refs = match refs_of(function, job, data) {
        Ok(v) => v,
        Err(d) => return d,
    };
    let closers = match closers_of(function, job, &unit, &arts.journal, &refs) {
        Ok(v) => v,
        Err(d) => return d,
    };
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
                return refuse(ERR_INVALID_ARGUMENT, RefusalKind::DateMalformed);
            }
            if epoch.is_empty() || !epoch.iter().all(u8::is_ascii_digit) {
                return refuse(ERR_INVALID_ARGUMENT, RefusalKind::EpochMalformed);
            }
            gen_slug(&arts.journal, &q_join(&[&date, b"-event-", &epoch]))
        }
    };
    let anchor = State::from_art(&arts.state).anchor;
    let rhythm = job.rhythm.as_ref().map(|r| match r {
        Rhythm::Stamped(v) | Rhythm::Stored(v) => v.clone(),
    });
    let it = Item {
        kind: Some(Kind::Entry),
        slug: Some(slug),
        anchor: Some(anchor),
        what: Some(what),
        group: job.group.clone(),
        rhythm,
        thread: job.thread.clone(),
        know,
        refs,
        closers,
        ..Default::default()
    };
    let mut journal = arts.journal;
    append_item(
        &mut journal,
        BlockKind::Journal,
        &item_text(&it, None),
        false,
    );
    Decision::Planned(Plan::write(vec![Write::Put {
        key: crate::contract::Key::unit_part(&unit, &Part::journal()),
        value: journal.bytes(),
    }]))
}

// ---------------------------------------------------------------- answer

pub fn answer_record(job: &Record, data: &Data, plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    let journal = Art::value(
        true,
        plan.put(&crate::contract::Key::unit_part(&unit, &Part::journal()))?,
        Some(BlockKind::Journal),
    );
    let at = journal.items.len().checked_sub(1)?;
    let rhythm = match &job.rhythm {
        Some(Rhythm::Stamped(value)) => gate_of(Function::EntryRecord, value, data).ok(),
        _ => None,
    };
    Some(Answer::Recorded {
        unit,
        entry: Entry::of(&journal, at)?,
        rhythm,
    })
}

// ---------------------------------------------------------------- the reads

/// The entry slug a show or a closure stands on: present, with today's line when empty.
fn present_entry_slug(function: Function, slug: &[u8]) -> Result<(), Decision> {
    if slug.is_empty() {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingEntrySlug,
        )));
    }
    Ok(())
}

/// The journal a read stands on and the last occurrence of the slug it names: the state and the
/// journal in one grouped read, the unit absent before any lookup, and today's miss line.
fn read_journal(
    function: Function,
    unit: &Unit,
    slug: &[u8],
    data: &Data,
) -> Result<(Art, usize), Decision> {
    let arts = fetch(data, unit, &[Part::journal()], function)?;
    known(&arts.state, unit, function)?;
    let at = arts.journal.last_occurrence(slug).ok_or_else(|| {
        Decision::refused(Refusal::new(
            function,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::EntryNotFound {
                slug: slug.to_vec(),
                unit: unit.as_bytes().to_vec(),
            },
        ))
    })?;
    Ok((arts.journal, at))
}

/// The list's filters read where today's record read them: each token whole, `--anchor=A<N>` and
/// `--group=<token>` accepted, a malformed group naming the token, everything else unknown.
fn filters_of(
    function: Function,
    filters: &[Bytes],
) -> Result<(Option<Bytes>, Option<Bytes>), Decision> {
    let mut anchor: Option<Bytes> = None;
    let mut group: Option<Bytes> = None;
    for a in filters {
        let rest = a.strip_prefix(b"--");
        let named = rest.and_then(|r| {
            let at = r.iter().position(|&c| c == b'=')?;
            Some((&r[..at], &r[at + 1..]))
        });
        if let Some((name, value)) = named {
            if name == b"anchor" {
                if let Some(digits) = value.strip_prefix(b"A") {
                    if !digits.is_empty() && digits.iter().all(u8::is_ascii_digit) {
                        anchor = Some(value.to_vec());
                        continue;
                    }
                }
            } else if name == b"group" {
                if !value.is_empty()
                    && value[0].is_ascii_alphanumeric()
                    && value
                        .iter()
                        .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
                {
                    group = Some(value.to_vec());
                    continue;
                }
                return Err(Decision::refused(Refusal::new(
                    function,
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::MalformedGroup {
                        argument: a.clone(),
                    },
                )));
            }
        }
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnknownOption {
                argument: a.clone(),
            },
        )));
    }
    Ok((anchor, group))
}

// ---------------------------------------------------------------- show

pub fn decide_entry_show(job: &EntryShow, data: &Data) -> Decision {
    let function = Function::EntryGet;
    if let Err(d) = present_unit(&job.unit, function) {
        return d;
    }
    if let Err(d) = present_entry_slug(function, &job.slug) {
        return d;
    }
    let unit = match unit_of(&job.unit, function) {
        Ok(u) => u,
        Err(d) => return d,
    };
    if let Err(d) = read_journal(function, &unit, &job.slug, data) {
        return d;
    }
    Decision::Planned(Plan::read())
}

pub fn answer_entry_show(
    job: &EntryShow,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    let journal = parse(data, &unit, &Part::journal(), Some(BlockKind::Journal));
    let at = journal.last_occurrence(&job.slug)?;
    Some(Answer::EntryShown {
        unit,
        entry: Entry::of(&journal, at)?,
        closed: EntryClosedState::of(&journal, at)?,
    })
}

// ---------------------------------------------------------------- list

pub fn decide_entry_list(job: &EntryList, data: &Data) -> Decision {
    let function = Function::EntryList;
    let unit = match unit_of(&job.unit, function) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let arts = match fetch(data, &unit, &[Part::journal()], function) {
        Ok(a) => a,
        Err(d) => return d,
    };
    if let Err(d) = known(&arts.state, &unit, function) {
        return d;
    }
    if let Err(d) = filters_of(function, &job.filters) {
        return d;
    }
    Decision::Planned(Plan::read())
}

pub fn answer_entry_list(
    job: &EntryList,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    let (anchor, group) = filters_of(Function::EntryList, &job.filters).ok()?;
    let journal = parse(data, &unit, &Part::journal(), Some(BlockKind::Journal));
    let mut entries = Vec::new();
    for (i, it) in journal.items.iter().enumerate() {
        if it.kind() != Kind::Entry {
            continue;
        }
        if anchor
            .as_ref()
            .is_some_and(|x| it.anchor.as_ref() != Some(x))
        {
            continue;
        }
        if group.as_ref().is_some_and(|x| it.group.as_ref() != Some(x)) {
            continue;
        }
        if let Some(item) = EntryItem::of(&journal, i) {
            entries.push(item);
        }
    }
    Some(Answer::EntryListed { unit, entries })
}

// ---------------------------------------------------------------- closure

pub fn decide_entry_closure(job: &EntryClosure, data: &Data) -> Decision {
    let function = Function::EntryClosure;
    if let Err(d) = present_unit(&job.unit, function) {
        return d;
    }
    if let Err(d) = present_entry_slug(function, &job.slug) {
        return d;
    }
    let unit = match unit_of(&job.unit, function) {
        Ok(u) => u,
        Err(d) => return d,
    };
    if let Err(d) = read_journal(function, &unit, &job.slug, data) {
        return d;
    }
    Decision::Planned(Plan::read())
}

pub fn answer_entry_closure(
    job: &EntryClosure,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    let journal = parse(data, &unit, &Part::journal(), Some(BlockKind::Journal));
    let at = journal.last_occurrence(&job.slug)?;
    let entry = journal.items.get(at)?;
    let mut closers = Vec::new();
    for it in journal.items.iter().skip(at.checked_add(1)?) {
        if it.kind() != Kind::Entry {
            continue;
        }
        for c in &it.closers {
            if !c.targets.iter().any(|t| t == &job.slug) {
                continue;
            }
            closers.push(EntryCloser {
                by: it.slug().to_vec(),
                by_anchor: it.anchor.clone().unwrap_or_default(),
                closer: c.clone(),
            });
        }
    }
    Some(Answer::EntryClosed {
        unit,
        slug: job.slug.clone(),
        occurrence: entry.occurrence,
        closed: entry.closed_by != 0,
        closers,
    })
}
