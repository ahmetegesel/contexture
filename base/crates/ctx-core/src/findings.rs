//! The knowledge's four writes and its two reads decided and answered: add, update, supersede,
//! drop, show, and list. Each decision reads only the data handed to it and returns a lack, a
//! refusal, or one plan of the whole knowledge; each answer reads the plan's landed value. The
//! refs are the job's own values, shape-checked as today's record checked them, never walked: the
//! command line walks them before its call and a module's data door never did. Nothing here reads
//! a file, the clock, the environment or a stream, and nothing starts a program.

use crate::contract::{
    Answer, Bytes, Code, Data, Decision, Field, Finding, FindingItem, Function, Landing, Part,
    Plan, Refusal, RefusalKind, Unit, Write, ERR_ENTITY_EXISTS, ERR_ENTITY_NOT_FOUND,
    ERR_INVALID_ARGUMENT,
};
use crate::job::{
    FindingAdd, FindingDrop, FindingList, FindingShow, FindingSupersede, FindingUpdate, Refs,
};
use crate::model::{item_text, Art, BlockKind, Item, Kind};
use crate::tasks::{
    append_item, drop_item, fetch, known, oneline, open, parse, present_unit, refs_check,
    refs_read, rewrite_item, unit_of,
};
use crate::text::nb;

/// The finding NAME rule the record applied to a new name and a supersedes value: a first ASCII
/// alphanumeric, then ASCII alphanumerics, underscores, dots, and dashes.
fn finding_name_ok(s: &[u8]) -> bool {
    !s.is_empty()
        && s[0].is_ascii_alphanumeric()
        && s.iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-'))
}

/// One refusal of the finding's own checks.
fn refuse(function: Function, code: Code, kind: RefusalKind) -> Decision {
    Decision::refused(Refusal::new(function, code, kind))
}

/// The state and the knowledge artifact a write stands on, after today's grouped read.
fn knowledge_of(data: &Data, unit: &Unit, function: Function) -> Result<(Art, Art), Decision> {
    let arts = fetch(data, unit, &[Part::knowledge()], function)?;
    let knowledge = parse(data, unit, &Part::knowledge(), Some(BlockKind::Knowledge));
    Ok((arts.state, knowledge))
}

/// The refs the job carries, read where today's record read them: a list's count and gap, each
/// element one line, then the full address shape. The command line's own walk already happened;
/// a door's list is neither walked nor asked.
fn refs_of(function: Function, refs: Option<&Refs>) -> Result<Vec<Bytes>, Decision> {
    let listed = match refs {
        None => Vec::new(),
        Some(r) => refs_read(function, b"refs", r)?,
    };
    for r in &listed {
        oneline(function, Field::RefsElement, r)?;
    }
    refs_check(function, &listed)?;
    Ok(listed)
}

/// The summary's carriage-return rule where today's record checked it.
fn summary_cr(function: Function, summary: Option<&Bytes>) -> Result<(), Decision> {
    if summary.is_some_and(|v| v.contains(&b'\r')) {
        return Err(refuse(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::HoldsCarriageReturn {
                field: Field::Summary,
            },
        ));
    }
    Ok(())
}

fn put_knowledge(unit: &Unit, knowledge: &Art) -> Write {
    Write::Put {
        key: crate::contract::Key::unit_part(unit, &Part::knowledge()),
        value: knowledge.bytes(),
    }
}

/// The finding a write's answer reads from its landed knowledge.
fn landed_finding(plan: &Plan, unit: &Unit, name: &[u8]) -> Option<Finding> {
    let bytes = plan.put(&crate::contract::Key::unit_part(unit, &Part::knowledge()))?;
    let knowledge = Art::value(true, bytes, Some(BlockKind::Knowledge));
    let at = knowledge.find_finding(name).ok()?;
    Finding::of(&knowledge, at)
}

fn missing(function: Function, name: &[u8], unit: &Unit) -> Decision {
    refuse(
        function,
        ERR_ENTITY_NOT_FOUND,
        RefusalKind::FindingNotFound {
            name: name.to_vec(),
            unit: unit.as_bytes().to_vec(),
        },
    )
}

// ---------------------------------------------------------------- add

pub fn decide_finding_add(job: &FindingAdd, data: &Data) -> Decision {
    let function = Function::FindingAdd;
    if let Err(d) = present_unit(&job.unit, function) {
        return d;
    }
    let unit = match unit_of(&job.unit, function) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let (state, mut knowledge) = match knowledge_of(data, &unit, function) {
        Ok(a) => a,
        Err(d) => return d,
    };
    if let Err(d) = known(&state, &unit, function) {
        return d;
    }
    if let Err(d) = open(&state, &unit, function) {
        return d;
    }
    if !finding_name_ok(&job.name) {
        return refuse(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MalformedFindingName {
                name: job.name.clone(),
            },
        );
    }
    if knowledge.find_finding(&job.name).is_ok() {
        return refuse(
            function,
            ERR_ENTITY_EXISTS,
            RefusalKind::FindingExists {
                name: job.name.clone(),
                unit: unit.as_bytes().to_vec(),
            },
        );
    }
    let supersedes = job.supersedes.clone().filter(|v| !v.is_empty());
    if let Some(sp) = &supersedes {
        if let Err(d) = oneline(function, Field::Supersedes, sp) {
            return d;
        }
        if !finding_name_ok(sp) {
            return refuse(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::SupersedesName { name: sp.clone() },
            );
        }
        if knowledge.find_finding(sp).is_err() {
            return missing(function, sp, &unit);
        }
    }
    let summary = match job.summary.as_ref() {
        Some(v) => v.clone(),
        None => {
            return refuse(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::MissingPayloadKey {
                    key: b"summary".to_vec(),
                },
            )
        }
    };
    if let Err(d) = summary_cr(function, Some(&summary)) {
        return d;
    }
    let reason = job
        .supersedes_reason
        .clone()
        .unwrap_or_else(|| b"superseded".to_vec());
    if let Err(d) = oneline(function, Field::SupersedesReason, &reason) {
        return d;
    }
    let refs = match refs_of(function, job.refs.as_ref()) {
        Ok(v) => v,
        Err(d) => return d,
    };
    let it = Item {
        kind: Some(Kind::Finding),
        name: Some(job.name.clone()),
        sup_name: supersedes,
        sup_reason: job.supersedes.is_some().then_some(reason),
        summary: Some(nb(&summary)),
        refs,
        ..Default::default()
    };
    append_item(
        &mut knowledge,
        BlockKind::Knowledge,
        &item_text(&it, None),
        false,
    );
    Decision::Planned(Plan::write(vec![put_knowledge(&unit, &knowledge)]))
}

pub fn answer_finding_add(
    job: &FindingAdd,
    _data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    Some(Answer::FindingAdded {
        finding: landed_finding(plan, &unit, &job.name)?,
        unit,
    })
}

// ---------------------------------------------------------------- update

pub fn decide_finding_update(job: &FindingUpdate, data: &Data) -> Decision {
    let function = Function::FindingUpdate;
    if let Err(d) = present_unit(&job.unit, function) {
        return d;
    }
    let unit = match unit_of(&job.unit, function) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let (state, mut knowledge) = match knowledge_of(data, &unit, function) {
        Ok(a) => a,
        Err(d) => return d,
    };
    if let Err(d) = known(&state, &unit, function) {
        return d;
    }
    if let Err(d) = open(&state, &unit, function) {
        return d;
    }
    let at = match knowledge.find_finding(&job.name) {
        Ok(i) => i,
        Err(_) => return missing(function, &job.name, &unit),
    };
    if let Err(d) = summary_cr(function, job.summary.as_ref()) {
        return d;
    }
    // today's update read its payload list and each element's one line, and never the address shape
    let refs = match job.refs.as_ref() {
        None => None,
        Some(r) => match refs_read(function, b"refs", r) {
            Ok(v) => {
                for x in &v {
                    if let Err(d) = oneline(function, Field::RefsElement, x) {
                        return d;
                    }
                }
                Some(v)
            }
            Err(d) => return d,
        },
    };
    let Some(item) = knowledge.items.get_mut(at) else {
        return missing(function, &job.name, &unit);
    };
    if let Some(v) = &job.summary {
        item.summary = Some(nb(v));
    }
    if let Some(rs) = refs {
        item.refs = rs;
    }
    rewrite_item(&mut knowledge, BlockKind::Knowledge, at);
    Decision::Planned(Plan::write(vec![put_knowledge(&unit, &knowledge)]))
}

pub fn answer_finding_update(
    job: &FindingUpdate,
    _data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    Some(Answer::FindingUpdated {
        finding: landed_finding(plan, &unit, &job.name)?,
        unit,
    })
}

// ---------------------------------------------------------------- supersede

pub fn decide_finding_supersede(job: &FindingSupersede, data: &Data) -> Decision {
    let function = Function::FindingSupersede;
    if let Err(d) = present_unit(&job.unit, function) {
        return d;
    }
    let unit = match unit_of(&job.unit, function) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let (state, mut knowledge) = match knowledge_of(data, &unit, function) {
        Ok(a) => a,
        Err(d) => return d,
    };
    if let Err(d) = known(&state, &unit, function) {
        return d;
    }
    if let Err(d) = open(&state, &unit, function) {
        return d;
    }
    if knowledge.find_finding(&job.old).is_err() {
        return missing(function, &job.old, &unit);
    }
    if knowledge.find_finding(&job.new).is_ok() {
        return refuse(
            function,
            ERR_ENTITY_EXISTS,
            RefusalKind::FindingExists {
                name: job.new.clone(),
                unit: unit.as_bytes().to_vec(),
            },
        );
    }
    let summary = match job.summary.as_ref() {
        Some(v) => v.clone(),
        None => {
            return refuse(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::MissingPayloadKey {
                    key: b"summary".to_vec(),
                },
            )
        }
    };
    if let Err(d) = summary_cr(function, Some(&summary)) {
        return d;
    }
    let reason = job.reason.clone().unwrap_or_else(|| b"superseded".to_vec());
    if let Err(d) = oneline(function, Field::Reason, &reason) {
        return d;
    }
    let refs = match refs_of(function, job.refs.as_ref()) {
        Ok(v) => v,
        Err(d) => return d,
    };
    let it = Item {
        kind: Some(Kind::Finding),
        name: Some(job.new.clone()),
        sup_name: Some(job.old.clone()),
        sup_reason: Some(reason),
        summary: Some(nb(&summary)),
        refs,
        ..Default::default()
    };
    append_item(
        &mut knowledge,
        BlockKind::Knowledge,
        &item_text(&it, None),
        false,
    );
    Decision::Planned(Plan::write(vec![put_knowledge(&unit, &knowledge)]))
}

pub fn answer_finding_supersede(
    job: &FindingSupersede,
    _data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    Some(Answer::FindingSuperseded {
        superseded: job.old.clone(),
        finding: landed_finding(plan, &unit, &job.new)?,
        unit,
    })
}

// ---------------------------------------------------------------- drop

pub fn decide_finding_drop(job: &FindingDrop, data: &Data) -> Decision {
    let function = Function::FindingDrop;
    if let Err(d) = present_unit(&job.unit, function) {
        return d;
    }
    let unit = match unit_of(&job.unit, function) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let (state, mut knowledge) = match knowledge_of(data, &unit, function) {
        Ok(a) => a,
        Err(d) => return d,
    };
    if let Err(d) = known(&state, &unit, function) {
        return d;
    }
    if let Err(d) = open(&state, &unit, function) {
        return d;
    }
    let at = match knowledge.find_finding(&job.name) {
        Ok(i) => i,
        Err(_) => return missing(function, &job.name, &unit),
    };
    drop_item(&mut knowledge, BlockKind::Knowledge, at);
    Decision::Planned(Plan::write(vec![put_knowledge(&unit, &knowledge)]))
}

pub fn answer_finding_drop(
    job: &FindingDrop,
    _data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    Some(Answer::FindingDropped {
        unit,
        name: job.name.clone(),
    })
}

// ---------------------------------------------------------------- show

pub fn decide_finding_show(job: &FindingShow, data: &Data) -> Decision {
    let function = Function::FindingGet;
    if let Err(d) = present_unit(&job.unit, function) {
        return d;
    }
    if job.name.is_empty() {
        return refuse(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingFindingName,
        );
    }
    if !finding_name_ok(&job.name) {
        return refuse(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MalformedFindingName {
                name: job.name.clone(),
            },
        );
    }
    let unit = match unit_of(&job.unit, function) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let (state, knowledge) = match knowledge_of(data, &unit, function) {
        Ok(a) => a,
        Err(d) => return d,
    };
    if let Err(d) = known(&state, &unit, function) {
        return d;
    }
    if knowledge.find_finding(&job.name).is_err() {
        return missing(function, &job.name, &unit);
    }
    Decision::Planned(Plan::read())
}

pub fn answer_finding_show(
    job: &FindingShow,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    let knowledge = parse(data, &unit, &Part::knowledge(), Some(BlockKind::Knowledge));
    let at = knowledge.find_finding(&job.name).ok()?;
    Some(Answer::FindingShown {
        unit,
        finding: Finding::of(&knowledge, at)?,
    })
}

// ---------------------------------------------------------------- list

pub fn decide_finding_list(job: &FindingList, data: &Data) -> Decision {
    let function = Function::FindingList;
    if let Err(d) = present_unit(&job.unit, function) {
        return d;
    }
    if job.which.is_empty() {
        return refuse(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingFindingName,
        );
    }
    if !matches!(job.which.as_slice(), b"active" | b"all") {
        return refuse(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::FindingListWord {
                word: job.which.clone(),
            },
        );
    }
    let unit = match unit_of(&job.unit, function) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let (state, _knowledge) = match knowledge_of(data, &unit, function) {
        Ok(a) => a,
        Err(d) => return d,
    };
    if let Err(d) = known(&state, &unit, function) {
        return d;
    }
    Decision::Planned(Plan::read())
}

pub fn answer_finding_list(
    job: &FindingList,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    let active = job.which == b"active";
    let knowledge = parse(data, &unit, &Part::knowledge(), Some(BlockKind::Knowledge));
    let mut findings = Vec::new();
    for (i, it) in knowledge.items.iter().enumerate() {
        if it.kind() != Kind::Finding {
            continue;
        }
        if active && knowledge.successor(it.name()).is_some() {
            continue;
        }
        if let Some(item) = FindingItem::of(&knowledge, i) {
            findings.push(item);
        }
    }
    Some(Answer::FindingListed { unit, findings })
}
