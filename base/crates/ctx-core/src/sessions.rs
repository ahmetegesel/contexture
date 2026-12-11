//! The session's writing verbs decided and answered: the stamp's anchor bump, the objective's
//! rewording, and the read-only reference units. Each decision reads only the data handed to it
//! and returns a lack, a refusal, or a plan of whole documents and the stamp's hook point; each
//! answer reads the plan's landed values and the data the decision stood on. Nothing here reads a
//! file, the clock, the environment or a stream, and nothing starts a program.

use crate::contract::{
    ident_valid, Anchor, Answer, Bytes, Data, Decision, Entry, Field, Function, GroupAnswer,
    HookPoint, HookTell, Key, Lacked, Landing, ListAnswer, Part, Plan, ReadCall, Refusal,
    RefusalKind, Unit, Write, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION,
    ERR_STORAGE_CORRUPT,
};
use crate::entry_text;
use crate::job::{Close, Objective, SetRefs, Stamp, UnitReopen};
use crate::model::{is_date, item_text, Art, BlockKind, Closer, Item, Kind, State};
use crate::tasks::{
    append_item, fetch, known, need, oneline, open, parse, present_unit, receipt_closers, unit_of,
};
use crate::text::q_join;

/// The state's write: the whole canonical document, as today's state write landed it.
fn put_state(unit: &Unit, state: &State) -> Write {
    Write::Put {
        key: Key::unit_part(unit, &Part::state()),
        value: state.text(),
    }
}

/// The journal's write: the whole canonical document.
fn put_journal(unit: &Unit, journal: &Art) -> Write {
    Write::Put {
        key: Key::unit_part(unit, &Part::journal()),
        value: journal.bytes(),
    }
}

/// The state the decision read, for an answer's previous value.
fn read_state(data: &Data, unit: &Unit) -> Art {
    parse(data, unit, &Part::state(), None)
}

/// A<n> plus one: today's count, with the digits the anchor check proved present.
fn next_anchor(anchor: &[u8]) -> Bytes {
    let n = String::from_utf8_lossy(&anchor[1..])
        .parse::<u64>()
        .unwrap_or(0)
        + 1;
    q_join(&[b"A", n.to_string().as_bytes()])
}

/// Stamp's own anchor check, today's: an A followed by digits, the rest allowed empty, so a bare
/// "A" bumps to "A1" as today's stamp did; the journal must carry its anchor line. The receipt
/// path's check stays stricter, because today's receipt path always was.
fn want_stamp_anchor(state: &Art, function: Function) -> Result<(), Decision> {
    let st = State::from_art(state);
    let ok = st.anchor.first() == Some(&b'A')
        && st.anchor[1..].iter().all(u8::is_ascii_digit)
        && st.has_anchor_line;
    if !ok {
        return Err(Decision::Refused(Refusal::new(
            function,
            ERR_STORAGE_CORRUPT,
            RefusalKind::AnchorMalformed {
                anchor: st.anchor.clone(),
            },
        )));
    }
    Ok(())
}

/// Every unit's state as today's whole-namespace read listed it: the namespace's keys first, then
/// each unit's state in the listing's order, one key a round so the storage calls stay today's.
fn all_states(data: &Data, function: Function) -> Result<Vec<(Bytes, Option<Bytes>)>, Decision> {
    let prefix = Key::new(Vec::new());
    let keys = match data.prefix(&prefix) {
        None => return Err(Decision::Lacked(Lacked::Prefix { prefix })),
        Some(ListAnswer::Failed(f)) => {
            return Err(Decision::Refused(Refusal::unreadable(
                function,
                ReadCall::List,
                f.clone(),
            )))
        }
        Some(ListAnswer::Keys(keys)) => keys.clone(),
    };
    let mut units: Vec<Bytes> = Vec::new();
    for k in &keys {
        let Some(u) = k.strip_suffix(b"/state") else {
            continue;
        };
        if u.contains(&b'/') || !ident_valid(u) {
            continue;
        }
        if !units.iter().any(|x| x == u) {
            units.push(u.to_vec());
        }
    }
    let mut out = Vec::new();
    for u in units {
        let key = Key::new(q_join(&[&u, b"/state"]));
        let asked = vec![key.clone()];
        match data.group(&asked) {
            None => return Err(Decision::Lacked(Lacked::Group { keys: asked })),
            Some(GroupAnswer::Failed(f)) => {
                return Err(Decision::Refused(Refusal::unreadable(
                    function,
                    ReadCall::Get,
                    f.clone(),
                )))
            }
            Some(GroupAnswer::Keys(vals)) => {
                let value = vals.first().and_then(|v| v.clone());
                out.push((u, value));
            }
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- stamp

pub fn decide_stamp(job: &Stamp, data: &Data) -> Decision {
    let function = Function::SessionStamp;
    if let Err(d) = present_unit(&job.unit, function) {
        return d;
    }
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
    if let Err(d) = open(&arts.state, &unit, function) {
        return d;
    }
    let date = match need(function, b"date", job.date.as_ref()) {
        Ok(v) => v.to_vec(),
        Err(d) => return d,
    };
    if !is_date(&date) {
        return Decision::Refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::DateMalformed,
        ));
    }
    if let Err(d) = want_stamp_anchor(&arts.state, function) {
        return d;
    }
    let mut state = State::from_art(&arts.state);
    let current = next_anchor(&state.anchor);
    state.anchor = current.clone();
    let mut journal = arts.journal;
    let anchor = Item {
        kind: Some(Kind::Anchor),
        anchor: Some(current.clone()),
        adate: Some(date),
        ..Default::default()
    };
    append_item(
        &mut journal,
        BlockKind::Journal,
        &item_text(&anchor, None),
        true,
    );
    let plan = Plan {
        writes: vec![put_state(&unit, &state), put_journal(&unit, &journal)],
        upkeep: None,
        hooks: vec![HookTell {
            point: HookPoint::Stamp,
            pairs: vec![
                (b"CTX_UNIT", unit.as_bytes().to_vec()),
                (b"CTX_ANCHOR", current),
            ],
        }],
    };
    Decision::Planned(plan)
}

pub fn answer_stamp(job: &Stamp, data: &Data, plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    let previous_anchor = State::from_art(&read_state(data, &unit)).anchor;
    let current_anchor = State::from_art(&Art::value(
        true,
        plan.put(&Key::unit_part(&unit, &Part::state()))?,
        None,
    ))
    .anchor;
    let journal = Art::value(
        true,
        plan.put(&Key::unit_part(&unit, &Part::journal()))?,
        Some(BlockKind::Journal),
    );
    let at = journal.items.len().checked_sub(1)?;
    Some(Answer::Stamped {
        unit,
        previous_anchor,
        current_anchor,
        receipt: Anchor::of(&journal, at)?,
    })
}

// ---------------------------------------------------------------- objective

pub fn decide_objective(job: &Objective, data: &Data) -> Decision {
    let function = Function::SessionObjective;
    if let Err(d) = present_unit(&job.unit, function) {
        return d;
    }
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
    if let Err(d) = open(&arts.state, &unit, function) {
        return d;
    }
    let objective = match need(function, b"objective", job.objective.as_ref()) {
        Ok(v) => v.to_vec(),
        Err(d) => return d,
    };
    if let Err(d) = oneline(function, Field::Objective, &objective) {
        return d;
    }
    let date = match need(function, b"date", job.date.as_ref()) {
        Ok(v) => v.to_vec(),
        Err(d) => return d,
    };
    if !is_date(&date) {
        return Decision::Refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::DateMalformed,
        ));
    }
    let mut state = State::from_art(&arts.state);
    let previous = state.objective.clone();
    if objective == previous {
        return Decision::Refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::ObjectiveUnchanged,
        ));
    }
    state.objective = objective.clone();
    let mut journal = arts.journal;
    let mut targets = Vec::new();
    for it in &journal.items {
        if it.kind() == Kind::Entry
            && it.closed_by == 0
            && it
                .what
                .as_deref()
                .is_some_and(|w| w.starts_with(entry_text::OBJECTIVE_RECEIPT))
        {
            targets.push(it.slug().to_vec());
        }
    }
    let mut closers = Vec::new();
    if !targets.is_empty() {
        closers.push(Closer {
            kind: b"CLOSES".to_vec(),
            targets,
            verdict: Some(b"superseded".to_vec()),
            reason: Some(entry_text::reworded_again()),
            xt: None,
            ..Default::default()
        });
    }
    let what = entry_text::objective_what(&previous, &objective);
    let base = q_join(&[&date, b"-objective"]);
    if let Err(d) = receipt_closers(&mut journal, &arts.state, function, &what, &base, closers) {
        return d;
    }
    Decision::Planned(Plan::write(vec![
        put_state(&unit, &state),
        put_journal(&unit, &journal),
    ]))
}

pub fn answer_objective(
    job: &Objective,
    data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    let previous_objective = State::from_art(&read_state(data, &unit)).objective;
    let objective = State::from_art(&Art::value(
        true,
        plan.put(&Key::unit_part(&unit, &Part::state()))?,
        None,
    ))
    .objective;
    let journal = Art::value(
        true,
        plan.put(&Key::unit_part(&unit, &Part::journal()))?,
        Some(BlockKind::Journal),
    );
    let at = journal.items.len().checked_sub(1)?;
    Some(Answer::Objective {
        unit,
        previous_objective,
        objective,
        receipt: Entry::of(&journal, at)?,
    })
}

// ---------------------------------------------------------------- refs

pub fn decide_refs(job: &SetRefs, data: &Data) -> Decision {
    let function = Function::SessionRefs;
    // today's dispatch took at most ninety-nine reference units before anything else
    if job.units.len() >= 99 {
        return Decision::Refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: job.units[98].clone(),
            },
        ));
    }
    if let Err(d) = present_unit(&job.unit, function) {
        return d;
    }
    let unit = match unit_of(&job.unit, function) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let states = match all_states(data, function) {
        Ok(v) => v,
        Err(d) => return d,
    };
    let target = match states.iter().find(|(u, _)| u == unit.as_bytes()) {
        Some((_, Some(v))) => Art::value(true, v, None),
        _ => Art::absent(),
    };
    if let Err(d) = open(&target, &unit, function) {
        return d;
    }
    for r in &job.units {
        if !ident_valid(r) {
            return Decision::Refused(Refusal::new(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::MalformedUnit { unit: r.clone() },
            ));
        }
        if !states.iter().any(|(u, v)| u == r && v.is_some()) {
            return Decision::Refused(Refusal::new(
                function,
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::UnitNotFound { unit: r.clone() },
            ));
        }
    }
    let mut state = State::from_art(&target);
    state.ref_sessions = Some(job.units.clone());
    Decision::Planned(Plan::write(vec![put_state(&unit, &state)]))
}

pub fn answer_refs(job: &SetRefs, _data: &Data, plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    let state = State::from_art(&Art::value(
        true,
        plan.put(&Key::unit_part(&unit, &Part::state()))?,
        None,
    ));
    Some(Answer::Refs {
        unit,
        ref_sessions: state.ref_sessions.unwrap_or_default(),
    })
}

// ---------------------------------------------------------------- close and reopen

/// A unit's lifecycle move refused: today's sentence over the unit, the status it stands in, the
/// one it must stand in, and the function that refuses.
fn unit_transition(function: Function, unit: &Unit, status: Bytes, allowed: Bytes) -> Decision {
    Decision::Refused(Refusal::new(
        function,
        ERR_INVALID_TRANSITION,
        RefusalKind::UnitTransition {
            unit: unit.as_bytes().to_vec(),
            status,
            allowed,
        },
    ))
}

pub fn decide_close(job: &Close, data: &Data) -> Decision {
    let function = Function::SessionClose;
    if let Err(d) = present_unit(&job.unit, function) {
        return d;
    }
    let unit = match unit_of(&job.unit, function) {
        Ok(u) => u,
        Err(d) => return d,
    };
    // the backlog and the journal are read beside the state, as today's close read them: an
    // absent journal closes the unit with no threads, never refusing
    let arts = match fetch(data, &unit, &[Part::backlog(), Part::journal()], function) {
        Ok(a) => a,
        Err(d) => return d,
    };
    if let Err(d) = known(&arts.state, &unit, function) {
        return d;
    }
    let mut state = State::from_art(&arts.state);
    if state.status != b"ACTIVE" {
        return unit_transition(function, &unit, state.status.clone(), b"ACTIVE".to_vec());
    }
    state.status = b"CLOSED".to_vec();
    Decision::Planned(Plan {
        writes: vec![put_state(&unit, &state)],
        upkeep: None,
        hooks: vec![HookTell {
            point: HookPoint::Close,
            pairs: vec![(b"CTX_UNIT", unit.as_bytes().to_vec())],
        }],
    })
}

pub fn answer_close(job: &Close, data: &Data, plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    let status = State::from_art(&Art::value(
        true,
        plan.put(&Key::unit_part(&unit, &Part::state()))?,
        None,
    ))
    .status;
    let kb = parse(data, &unit, &Part::backlog(), Some(BlockKind::Backlog));
    let kj = parse(data, &unit, &Part::journal(), Some(BlockKind::Journal));
    let open_tasks: Vec<Bytes> = kb
        .items
        .iter()
        .filter(|it| it.kind() == Kind::Task && it.status() != b"DONE")
        .map(|it| it.slug().to_vec())
        .collect();
    let audit = crate::audit::audit_json(unit.as_bytes(), &kb, &kj);
    Some(Answer::Closed {
        unit,
        status,
        open_tasks,
        audit,
    })
}

pub fn decide_reopen(job: &UnitReopen, data: &Data) -> Decision {
    let function = Function::SessionReopen;
    if let Err(d) = present_unit(&job.unit, function) {
        return d;
    }
    let unit = match unit_of(&job.unit, function) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let arts = match fetch(data, &unit, &[], function) {
        Ok(a) => a,
        Err(d) => return d,
    };
    if let Err(d) = known(&arts.state, &unit, function) {
        return d;
    }
    let mut state = State::from_art(&arts.state);
    if state.status != b"CLOSED" {
        return unit_transition(function, &unit, state.status.clone(), b"CLOSED".to_vec());
    }
    state.status = b"ACTIVE".to_vec();
    Decision::Planned(Plan::write(vec![put_state(&unit, &state)]))
}

pub fn answer_reopen(
    job: &UnitReopen,
    _data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    let status = State::from_art(&Art::value(
        true,
        plan.put(&Key::unit_part(&unit, &Part::state()))?,
        None,
    ))
    .status;
    Some(Answer::Reopened { unit, status })
}
