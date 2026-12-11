//! The unit's first write, decided and answered: the state at A1 with its objective and repos,
//! the empty backlog and knowledge, and the journal's first anchor, whose attention carries the
//! version-control branch line when the command line hands none, or the data door's own text as
//! it always did. The decision reads only the data handed to it and returns the version-control
//! lack, the unit-keys lack, a refusal, or a plan of the four fresh artifacts; the answer reads
//! the plan's landed state. Nothing here reads a file, the clock, the environment or a stream,
//! and nothing starts a program: the core asks for the branch line and the loop answers it by
//! git's status as today.

use crate::contract::{
    Answer, Data, Decision, Field, Function, Key, Lacked, Landing, ListAnswer, Part, Plan,
    ReadCall, Refusal, RefusalKind, Unit, Write, ERR_ENTITY_EXISTS, ERR_INVALID_ARGUMENT,
};
use crate::entry_text;
use crate::job::{Attention, Bootstrap, Listed, Repos};
use crate::model::{item_text, Art, Item, Kind, State};
use crate::tasks::{need, oneline, present_unit, unit_of};

/// The repositories a bootstrap lists, read where today's record read them: after the unit,
/// objective, and attention checks, a count that is not digits refusing before its elements.
fn repos_read(function: Function, repos: &Repos) -> Result<Vec<Vec<u8>>, Decision> {
    let v = match repos {
        Repos::Handed(v) => v.clone(),
        Repos::Listed(Listed { count, items }) => {
            if count.is_empty() || !count.iter().all(u8::is_ascii_digit) {
                return Err(Decision::Refused(Refusal::new(
                    function,
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::MalformedReposCount,
                )));
            }
            let n: usize = String::from_utf8_lossy(count).parse().unwrap_or(0);
            let mut v = Vec::new();
            for i in 1..=n {
                match items.get(i - 1) {
                    Some(x) => v.push(x.clone()),
                    None => {
                        return Err(Decision::Refused(Refusal::new(
                            function,
                            ERR_INVALID_ARGUMENT,
                            RefusalKind::ReposLacksElement { element: i },
                        )))
                    }
                }
            }
            v
        }
    };
    for x in &v {
        oneline(function, Field::ReposElement, x)?;
    }
    Ok(v)
}

/// The bootstrap's one decision round.
pub fn decide_bootstrap(job: &Bootstrap, data: &Data) -> Decision {
    let function = Function::SessionCreate;
    if let Err(d) = present_unit(&job.unit, function) {
        return d;
    }
    let unit = match unit_of(&job.unit, function) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let objective = match need(function, b"objective", job.objective.as_ref()) {
        Ok(v) => v.to_vec(),
        Err(d) => return d,
    };
    // today's record needed the attention before it checked either value; the command line hands
    // none and the core asks the version-control state in its own words, while a data door hands
    // today's payload text, which it requires as before
    let attention = match &job.attention {
        Attention::Given(None) => {
            return Decision::Refused(Refusal::new(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::MissingPayloadKey {
                    key: b"attention".to_vec(),
                },
            ));
        }
        Attention::Given(Some(given)) => {
            if let Err(d) = oneline(function, Field::Objective, &objective) {
                return d;
            }
            if let Err(d) = oneline(function, Field::Attention, given) {
                return d;
            }
            given.clone()
        }
        Attention::Derived => {
            if let Err(d) = oneline(function, Field::Objective, &objective) {
                return d;
            }
            let Some(branch) = data.branch() else {
                return Decision::Lacked(Lacked::VersionControl);
            };
            let attention = entry_text::fresh_unit_attention(&objective, branch);
            if let Err(d) = oneline(function, Field::Attention, &attention) {
                return d;
            }
            attention
        }
    };
    let repos = match repos_read(function, &job.repos) {
        Ok(v) => v,
        Err(d) => return d,
    };
    // today's create refused any key under the unit's prefix, a leftover of any kind included
    let prefix = Key::unit_prefix(&unit);
    match data.prefix(&prefix) {
        None => return Decision::Lacked(Lacked::Prefix { prefix }),
        Some(ListAnswer::Failed(f)) => {
            return Decision::Refused(Refusal::unreadable(function, ReadCall::List, f.clone()))
        }
        Some(ListAnswer::Keys(keys)) if !keys.is_empty() => {
            return Decision::Refused(Refusal::new(
                function,
                ERR_ENTITY_EXISTS,
                RefusalKind::UnitExists {
                    unit: unit.as_bytes().to_vec(),
                },
            ));
        }
        Some(ListAnswer::Keys(_)) => {}
    }
    let state = State {
        status: b"ACTIVE".to_vec(),
        anchor: b"A1".to_vec(),
        has_anchor_line: true,
        objective,
        repos,
        ..State::default()
    };
    let anchor = Item {
        kind: Some(Kind::Anchor),
        anchor: Some(b"A1".to_vec()),
        cont: Some(b"A0".to_vec()),
        att: Some(attention),
        ..Default::default()
    };
    let plan = Plan::write(vec![
        Write::Put {
            key: Key::unit_part(&unit, &Part::state()),
            value: state.text(),
        },
        Write::Put {
            key: Key::unit_part(&unit, &Part::backlog()),
            value: Vec::new(),
        },
        Write::Put {
            key: Key::unit_part(&unit, &Part::knowledge()),
            value: Vec::new(),
        },
        Write::Put {
            key: Key::unit_part(&unit, &Part::journal()),
            value: item_text(&anchor, None),
        },
    ]);
    Decision::Planned(plan)
}

/// The answer after the four fresh artifacts landed: the state, as the record's data protocol
/// prints it for the state view and the data program.
pub fn answer_bootstrap(
    job: &Bootstrap,
    _data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    let bytes = plan.put(&Key::unit_part(&unit, &Part::state()))?;
    let state = State::from_art(&Art::value(true, bytes, None));
    Some(Answer::Bootstrapped { unit, state })
}
