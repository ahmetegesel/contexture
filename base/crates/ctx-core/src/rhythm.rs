//! The rhythm verbs decided and answered: the list's catalog, the line `ctx rhythm current` prints
//! from a unit's last stamped entry, and the show verb's effective copy. A rhythm is a file of the
//! workspace outside the store, so the core asks the loop for it in its own words and holds no
//! grammar or path of its own beyond the stamp's shape; nothing here reads a file, the clock, the
//! environment, or a stream, and nothing starts a program.

use crate::contract::{
    ident_valid, Answer, Data, Decision, Function, Lacked, Part, Plan, Refusal, RefusalKind,
    RhythmAnswer, RhythmCurrent, RhythmText, Unit, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
};
use crate::job::{RhythmCurrent as CurrentJob, RhythmList, RhythmShow};
use crate::model::{Art, BlockKind, Kind};
use crate::tasks::{fetch, known, parse, unit_of};

/// The line the current verb prints, decided from the journal and the rhythm the last stamp names.
fn current_of(unit: &Unit, data: &Data) -> Option<RhythmCurrent> {
    if !data.rhythm_module()? {
        return Some(RhythmCurrent::Absent);
    }
    let journal = parse(data, unit, &Part::journal(), Some(BlockKind::Journal));
    let Some(i) = last_stamp(&journal) else {
        return Some(RhythmCurrent::None);
    };
    let item = &journal.items[i];
    let entry = item.slug().to_vec();
    let stamp = item.rhythm.clone().unwrap_or_default();
    let words: Vec<&[u8]> = stamp
        .split(|&c| matches!(c, b' ' | b'\t' | b'\n'))
        .filter(|w| !w.is_empty())
        .collect();
    let first = words.first().copied().unwrap_or_default();
    let stale = || RhythmCurrent::Stale {
        stamp: stamp.clone(),
        entry: entry.clone(),
        first: first.to_vec(),
    };
    if words.len() != 3 || !ident_valid(words[0]) {
        return Some(stale());
    }
    let (name, step, gate) = (words[0], words[1], words[2]);
    let Some(RhythmAnswer::Steps { steps, .. }) = data.rhythm(name) else {
        return Some(stale());
    };
    let want: u64 = String::from_utf8_lossy(step).parse().unwrap_or(0);
    let Some(at) = steps.iter().position(|s| s.step == want) else {
        return Some(stale());
    };
    if steps[at].gate != gate {
        return Some(stale());
    }
    Some(RhythmCurrent::At {
        name: name.to_vec(),
        step: step.to_vec(),
        gate: gate.to_vec(),
        entry,
        next: steps.get(at + 1).cloned(),
    })
}

/// The last journal entry carrying a rhythm stamp, in record order.
fn last_stamp(journal: &Art) -> Option<usize> {
    journal
        .items
        .iter()
        .rposition(|it| it.kind() == Kind::Entry && it.rhythm.is_some())
}

/// The name a stamp's shape asks the rhythm's owner for, when it asks one at all.
fn asked(stamp: &[u8]) -> Option<Vec<u8>> {
    let words: Vec<&[u8]> = stamp
        .split(|&c| matches!(c, b' ' | b'\t' | b'\n'))
        .filter(|w| !w.is_empty())
        .collect();
    if words.len() == 3 && ident_valid(words[0]) {
        Some(words[0].to_vec())
    } else {
        None
    }
}

/// ctx rhythm list: the loop's catalog of the workspace's rhythms.
pub fn decide_rhythm_list(_job: &RhythmList, data: &Data) -> Decision {
    if data.rhythm_catalog().is_none() {
        return Decision::Lacked(Lacked::RhythmCatalog);
    }
    Decision::Planned(Plan::read())
}

pub fn answer_rhythm_list(_job: &RhythmList, data: &Data) -> Option<Answer> {
    Some(Answer::RhythmsListed {
        catalog: data.rhythm_catalog()?.clone(),
    })
}

/// ctx rhythm current: the unit's state and journal, the rhythm module's presence, and the steps
/// the last stamp's name asks for. A unit the record lacks refuses with the entry listing's own
/// line, as today's current did.
pub fn decide_rhythm_current(job: &CurrentJob, data: &Data) -> Decision {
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
    if data.rhythm_module().is_none() {
        return Decision::Lacked(Lacked::RhythmModule);
    }
    if !data.rhythm_module().unwrap_or(false) {
        return Decision::Planned(Plan::read());
    }
    let Some(i) = last_stamp(&arts.journal) else {
        return Decision::Planned(Plan::read());
    };
    let Some(stamp) = arts.journal.items[i].rhythm.as_deref() else {
        return Decision::Planned(Plan::read());
    };
    match asked(stamp) {
        Some(name) => match data.rhythm(&name) {
            Some(_) => Decision::Planned(Plan::read()),
            None => Decision::Lacked(Lacked::Rhythm { name }),
        },
        None => Decision::Planned(Plan::read()),
    }
}

pub fn answer_rhythm_current(job: &CurrentJob, data: &Data) -> Option<Answer> {
    let unit = Unit::new(&job.unit).ok()?;
    Some(Answer::RhythmCurrent {
        current: current_of(&unit, data)?,
    })
}

/// ctx rhythm show: the name's rule, then the effective copy the loop reads.
pub fn decide_rhythm_show(job: &RhythmShow, data: &Data) -> Decision {
    if !ident_valid(&job.name) {
        return Decision::refused(Refusal::new(
            Function::RhythmShow,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RhythmShowName {
                name: job.name.clone(),
            },
        ));
    }
    match data.rhythm_text(&job.name) {
        None => Decision::Lacked(Lacked::RhythmText {
            name: job.name.clone(),
        }),
        Some(RhythmText::Missing) => Decision::refused(Refusal::new(
            Function::RhythmShow,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::NoSuchRhythm {
                name: job.name.clone(),
            },
        )),
        Some(RhythmText::Unreadable | RhythmText::Text(_)) => Decision::Planned(Plan::read()),
    }
}

pub fn answer_rhythm_show(job: &RhythmShow, data: &Data) -> Option<Answer> {
    match data.rhythm_text(&job.name)? {
        RhythmText::Text(body) => Some(Answer::RhythmShown {
            name: job.name.clone(),
            body: body.clone(),
        }),
        RhythmText::Unreadable => Some(Answer::RhythmUnreadable {
            name: job.name.clone(),
        }),
        RhythmText::Missing => None,
    }
}
