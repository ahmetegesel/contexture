//! The eight task verbs decided and answered: each decision reads only the data handed to it
//! and returns a lack, a refusal, or a plan of whole documents and hooks; each answer reads the
//! plan's landed values, or the data for a read, and returns typed data. Nothing here reads a
//! file, the clock, the environment or a stream, and nothing starts a program.

use crate::contract::{
    ref_shape_ok, Answer, Data, Decision, Entry, Fetched, Function, GroupAnswer, HookPoint,
    HookTell, Label, Lacked, Landing, Part, Plan, Refusal, Task, TaskShape, Unit, Write,
    ERR_ENTITY_EXISTS, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION,
    ERR_STORAGE_CORRUPT, ERR_UNIT_CLOSED,
};
use crate::contract::{AddressOutcome, Key, Ref};
use crate::job::{Add, Complete, Drop, List, Move, Refs, Show, Update};
use crate::model::{is_date, item_text, next_kind, Art, BlockKind, Item, Kind, State};
use crate::text::{escape, nb, q_join, split_text, Line};

// ---------------------------------------------------------------- the fetched round

/// The artifacts a task verb reads: state always, the parts it asked for, absent when the store
/// held none.
struct Arts {
    state: Art,
    backlog: Art,
    journal: Art,
}

/// The keys a verb reads for one unit: the state first, then each part asked, once each.
fn keys_of(unit: &Unit, parts: &[Part]) -> Vec<Key> {
    let mut keys = vec![Key::unit_part(unit, &Part::state())];
    for p in parts {
        let k = Key::unit_part(unit, p);
        if !keys.contains(&k) {
            keys.push(k);
        }
    }
    keys
}

fn parse(data: &Data, unit: &Unit, p: &Part, block: Option<BlockKind>) -> Art {
    match data.value(&Key::unit_part(unit, p)) {
        Some(Fetched::Value(v)) => Art::value(true, v, block),
        _ => Art::absent(),
    }
}

/// The reads a verb stands on: the whole group first, today's one batched get; when that call
/// fails, the state alone and then each part alone, so the storage calls stay today's and a
/// missing state still answers before an unreadable part. A read that fails is a refusal of the
/// core's own kind carrying the storage's exit code and line as values, never an absent key.
fn lacks(data: &Data, unit: &Unit, parts: &[Part], label: Label) -> Result<(), Decision> {
    let keys = keys_of(unit, parts);
    match data.group(&keys) {
        None => return Err(Decision::Lacked(Lacked::Group { keys })),
        Some(GroupAnswer::Keys(_)) => return Ok(()),
        Some(GroupAnswer::Failed(_)) => {}
    }
    let state = vec![keys[0].clone()];
    match data.group(&state) {
        None => return Err(Decision::Lacked(Lacked::Group { keys: state })),
        Some(GroupAnswer::Failed(f)) => {
            return Err(Decision::Refused(Refusal::unreadable(label, f.clone())))
        }
        Some(GroupAnswer::Keys(vals)) => {
            // the state is absent: the unit is not found, and its parts are never read
            if vals.first().is_none_or(|v| v.is_none()) {
                return Ok(());
            }
        }
    }
    for key in &keys[1..] {
        let one = vec![key.clone()];
        match data.group(&one) {
            None => return Err(Decision::Lacked(Lacked::Group { keys: one })),
            Some(GroupAnswer::Failed(f)) => {
                return Err(Decision::Refused(Refusal::unreadable(label, f.clone())))
            }
            Some(GroupAnswer::Keys(_)) => {}
        }
    }
    Ok(())
}

fn fetch(data: &Data, unit: &Unit, parts: &[Part], label: Label) -> Result<Arts, Decision> {
    lacks(data, unit, parts, label)?;
    Ok(Arts {
        state: parse(data, unit, &Part::state(), None),
        backlog: parse(data, unit, &Part::backlog(), Some(BlockKind::Backlog)),
        journal: parse(data, unit, &Part::journal(), Some(BlockKind::Journal)),
    })
}

// ---------------------------------------------------------------- the checks

pub(crate) fn unit_of(raw: &[u8], label: Label) -> Result<Unit, Decision> {
    Unit::new(raw).map_err(|_| {
        Decision::Refused(Refusal::new(
            label,
            ERR_INVALID_ARGUMENT,
            &q_join(&[b"malformed unit '", raw, b"'"]),
        ))
    })
}

pub(crate) fn present_unit(raw: &[u8], label: Label) -> Result<(), Decision> {
    if raw.is_empty() {
        return Err(Decision::Refused(Refusal::new(
            label,
            ERR_INVALID_ARGUMENT,
            b"missing the unit",
        )));
    }
    Ok(())
}

fn present_slug(raw: &[u8], label: Label) -> Result<(), Decision> {
    if raw.is_empty() {
        return Err(Decision::Refused(Refusal::new(
            label,
            ERR_INVALID_ARGUMENT,
            b"missing the task slug",
        )));
    }
    Ok(())
}

fn known(state: &Art, unit: &Unit, label: Label) -> Result<(), Decision> {
    if state.present {
        return Ok(());
    }
    Err(Decision::Refused(Refusal::new(
        label,
        ERR_ENTITY_NOT_FOUND,
        &q_join(&[b"unit '", unit.as_bytes(), b"' not found"]),
    )))
}

fn open(state: &Art, unit: &Unit, label: Label) -> Result<(), Decision> {
    if State::from_art(state).status == b"CLOSED" {
        return Err(Decision::Refused(Refusal::new(
            label,
            ERR_UNIT_CLOSED,
            &q_join(&[
                b"unit '",
                unit.as_bytes(),
                b"' is CLOSED; a closed unit takes no writes",
            ]),
        )));
    }
    Ok(())
}

pub(crate) fn oneline(label: Label, name: &[u8], v: &[u8]) -> Result<(), Decision> {
    if v.contains(&b'\n') {
        return Err(Decision::Refused(Refusal::new(
            label,
            ERR_INVALID_ARGUMENT,
            &q_join(&[name, b" takes one line"]),
        )));
    }
    if v.contains(&b'\r') {
        return Err(Decision::Refused(Refusal::new(
            label,
            ERR_INVALID_ARGUMENT,
            &q_join(&[name, b" holds a carriage return"]),
        )));
    }
    Ok(())
}

fn nocr(label: Label, name: &[u8], v: Option<&[u8]>) -> Result<(), Decision> {
    if v.is_some_and(|v| v.contains(&b'\r')) {
        return Err(Decision::Refused(Refusal::new(
            label,
            ERR_INVALID_ARGUMENT,
            &q_join(&[name, b" holds a carriage return"]),
        )));
    }
    Ok(())
}

pub(crate) fn need<'a>(
    label: Label,
    key: &[u8],
    v: Option<&'a Vec<u8>>,
) -> Result<&'a [u8], Decision> {
    v.map(|v| v.as_slice()).ok_or_else(|| {
        Decision::Refused(Refusal::new(
            label,
            ERR_INVALID_ARGUMENT,
            &q_join(&[b"missing payload key ", key]),
        ))
    })
}

/// The record's ref shape check: the retired short owners refused by name, then the full
/// address shape. The app's own shape and suggestion check runs before the call, as today.
fn refs_check(label: Label, refs: &[Vec<u8>]) -> Result<(), Decision> {
    const SHORT: &[&[u8]] = &[
        b"journal#",
        b"knowledge#",
        b"backlog#",
        b"lane#",
        b"task#",
        b"finding#",
        b"entry#",
        b"journal.md#",
        b"knowledge.md#",
        b"backlog.md#",
    ];
    for r in refs {
        if SHORT.iter().any(|p| r.starts_with(p)) {
            return Err(Decision::Refused(Refusal::new(
                label,
                ERR_INVALID_ARGUMENT,
                &q_join(&[
                    b"malformed ref '",
                    &escape(r),
                    b"': a reference is a full address <owner>#<path>",
                ]),
            )));
        }
        if !ref_shape_ok(r) {
            return Err(Decision::Refused(Refusal::new(
                label,
                ERR_INVALID_ARGUMENT,
                &q_join(&[
                    b"malformed ref '",
                    &escape(r),
                    b"': a reference is <owner>#<path>, one token without blanks, control characters, or double quotes",
                ]),
            )));
        }
    }
    Ok(())
}

/// The distinct refs whose shape lets the address question be asked, in first-occurrence order.
fn askable(refs: &[Vec<u8>]) -> Vec<Ref> {
    let mut out: Vec<Ref> = Vec::new();
    for r in refs {
        if let Ok(rf) = Ref::new(r) {
            if !out.contains(&rf) {
                out.push(rf);
            }
        }
    }
    out
}

/// The values a job's addresses are asked about before its list is read: every value the app
/// handed, or the payload's elements as far as its door read them.
fn refs_peek(refs: &Refs) -> Vec<Vec<u8>> {
    match refs {
        Refs::Handed(v) => v.clone(),
        Refs::Listed(l) => l.items.clone(),
    }
}

/// The references read where today's record read them, so a malformed payload list refuses at
/// today's point of the checks, under the label's function.
fn refs_read(label: Label, key: &[u8], refs: &Refs) -> Result<Vec<Vec<u8>>, Decision> {
    match refs {
        Refs::Handed(v) => Ok(v.clone()),
        Refs::Listed(l) => {
            if l.count.is_empty() || !l.count.iter().all(u8::is_ascii_digit) {
                return Err(Decision::Refused(Refusal::new(
                    label,
                    ERR_INVALID_ARGUMENT,
                    &q_join(&[b"malformed list count ", key, b".count"]),
                )));
            }
            let n: usize = String::from_utf8_lossy(&l.count).parse().unwrap_or(0);
            let mut v = Vec::new();
            for i in 1..=n {
                match l.items.get(i - 1) {
                    Some(x) => v.push(x.clone()),
                    None => {
                        return Err(Decision::Refused(Refusal::new(
                            label,
                            ERR_INVALID_ARGUMENT,
                            &q_join(&[
                                b"the list ",
                                key,
                                b" lacks element ",
                                i.to_string().as_bytes(),
                            ]),
                        )))
                    }
                }
            }
            Ok(v)
        }
    }
}

/// One address question unanswered by this data: a lack; the refusals are examined after every
/// address has been answered, in value order, as the app examined them before its call.
fn address_lack(data: &Data, refs: &[Vec<u8>]) -> Option<Decision> {
    for r in askable(refs) {
        if data.address(&r).is_none() {
            return Some(Decision::Lacked(Lacked::Address { address: r }));
        }
    }
    None
}

fn addresses_seen(data: &Data, label: Label, refs: &[Vec<u8>]) -> Result<(), Decision> {
    for r in askable(refs) {
        let owner = r.owner();
        let reason = match data.address(&r) {
            Some(AddressOutcome::Seen) => continue,
            Some(AddressOutcome::Missing) => {
                q_join(&[b"ref '", r.as_bytes(), b"': target not found"])
            }
            Some(AddressOutcome::NoSuchOwner) => q_join(&[
                b"ref '",
                r.as_bytes(),
                b"': owner '",
                owner,
                b"' is not installed",
            ]),
            Some(AddressOutcome::NoGetVerb) => q_join(&[
                b"ref '",
                r.as_bytes(),
                b"': owner '",
                owner,
                b"' has no get verb",
            ]),
            None => q_join(&[b"ref '", r.as_bytes(), b"': target not found"]),
        };
        return Err(Decision::Refused(Refusal::new(
            label,
            ERR_ENTITY_NOT_FOUND,
            &reason,
        )));
    }
    Ok(())
}

// ---------------------------------------------------------------- the document edits

fn splice(art: &mut Art, a: usize, b: usize, text: &[u8]) {
    art.present = true;
    let pieces: Vec<Vec<u8>> = split_text(text).into_iter().map(<[u8]>::to_vec).collect();
    let start = a.saturating_sub(1).min(art.lines.len());
    let after = b.min(art.lines.len());
    let mut out: Vec<Line> = Vec::with_capacity(art.lines.len() + pieces.len());
    out.extend_from_slice(&art.lines[..start]);
    for p in pieces {
        out.push(Line { body: p, cr: false });
    }
    out.extend_from_slice(&art.lines[after..]);
    art.lines = out;
}

/// The canonical bytes of an edited artifact read back into its items, as the record's engine
/// re-read every staged write.
fn reread(art: &mut Art, block: BlockKind) {
    let bytes = art.bytes();
    *art = Art::value(true, &bytes, Some(block));
}

/// Append one rendered item, with the blank separator a non-anchor append carries.
fn append_item(art: &mut Art, block: BlockKind, text: &[u8], is_anchor: bool) {
    art.present = true;
    art.block = Some(block);
    while art.lines.last().is_some_and(|l| l.body.is_empty()) {
        art.lines.pop();
    }
    if !art.lines.is_empty() && !is_anchor {
        art.lines.push(Line {
            body: Vec::new(),
            cr: false,
        });
    }
    let at = art.lines.len() + 1;
    splice(art, at, at - 1, text);
    art.eofnl = true;
    reread(art, block);
}

fn rewrite_item(art: &mut Art, block: BlockKind, i: usize) {
    let Some(it) = art.items.get(i) else {
        return;
    };
    let text = item_text(it, next_kind(art, i));
    let (a, b) = (it.head_line, it.end_line);
    let last = i + 1 == art.items.len();
    splice(art, a, b, &text);
    if last {
        art.eofnl = true;
    }
    reread(art, block);
}

fn drop_item(art: &mut Art, block: BlockKind, i: usize) {
    let Some(it) = art.items.get(i) else {
        return;
    };
    let (a, b) = (it.head_line, it.end_line);
    splice(art, a, b, b"");
    while art.lines.last().is_some_and(|l| l.body.is_empty()) {
        art.lines.pop();
    }
    reread(art, block);
}

fn gen_slug(art: &Art, base: &[u8]) -> Vec<u8> {
    let mut s = base.to_vec();
    while art.held(&s).is_some() {
        s.extend_from_slice(b"-1");
    }
    s
}

fn want_anchor(state: &Art, label: Label) -> Result<(), Decision> {
    let st = State::from_art(state);
    let ok = st.anchor.first() == Some(&b'A')
        && st.anchor.len() > 1
        && st.anchor[1..].iter().all(u8::is_ascii_digit)
        && st.has_anchor_line;
    if !ok {
        return Err(Decision::Refused(Refusal::new(
            label,
            ERR_STORAGE_CORRUPT,
            &q_join(&[
                b"the state's current_anchor '",
                &st.anchor,
                b"' is not A<N>",
            ]),
        )));
    }
    Ok(())
}

/// Append the receipt entry and answer its item index.
fn receipt(
    journal: &mut Art,
    state: &Art,
    label: Label,
    what: &[u8],
    base: &[u8],
) -> Result<usize, Decision> {
    want_anchor(state, label)?;
    let anchor = State::from_art(state).anchor;
    let slug = gen_slug(journal, base);
    let it = Item {
        kind: Some(Kind::Entry),
        slug: Some(slug),
        anchor: Some(anchor),
        what: Some(what.to_vec()),
        thread: Some(b"none".to_vec()),
        ..Default::default()
    };
    append_item(journal, BlockKind::Journal, &item_text(&it, None), false);
    Ok(journal.items.len() - 1)
}

fn put_backlog(unit: &Unit, backlog: &Art) -> Write {
    Write::Put {
        key: Key::unit_part(unit, &Part::backlog()),
        value: backlog.bytes(),
    }
}

fn put_journal(unit: &Unit, journal: &Art) -> Write {
    Write::Put {
        key: Key::unit_part(unit, &Part::journal()),
        value: journal.bytes(),
    }
}

fn landing_hook(unit: &Unit, act: &'static [u8], slug: &[u8]) -> HookTell {
    HookTell {
        point: HookPoint::TaskLanding,
        pairs: vec![
            (b"CTX_UNIT", unit.as_bytes().to_vec()),
            (b"CTX_ACT", act.to_vec()),
            (b"CTX_SLUGS", slug.to_vec()),
        ],
    }
}

fn plan_write(mut plan: Plan, hook: HookTell) -> Decision {
    plan.hooks.push(hook);
    Decision::Planned(plan)
}

// ---------------------------------------------------------------- the answers

fn landed(landing: &Landing) -> bool {
    landing.landed()
}

/// The task an answer reads from a plan's landed backlog.
fn planned_task(plan: &Plan, unit: &Unit, slug: &[u8]) -> Option<Task> {
    let bytes = plan.put(&Key::unit_part(unit, &Part::backlog()))?;
    let a = Art::value(true, bytes, Some(BlockKind::Backlog));
    let i = a.find_task(slug).ok()?;
    Task::of(&a, i)
}

/// The task a read answer reads from the fetched data.
fn fetched_task(data: &Data, unit: &Unit, slug: &[u8]) -> Option<Task> {
    let a = parse(data, unit, &Part::backlog(), Some(BlockKind::Backlog));
    let i = a.find_task(slug).ok()?;
    Task::of(&a, i)
}

// ---------------------------------------------------------------- add

pub fn decide_add(job: &Add, data: &Data) -> Decision {
    let label = Label::Function(Function::TaskAdd);
    if let Err(d) = present_unit(&job.unit, label) {
        return d;
    }
    if let Err(d) = present_slug(&job.slug, label) {
        return d;
    }
    let unit = match unit_of(&job.unit, label) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let arts = match fetch(data, &unit, &[Part::backlog()], label) {
        Ok(a) => a,
        Err(d) => return d,
    };
    let verb = Label::Verb(crate::contract::TaskVerb::Add);
    let peek = job.refs.as_ref().map(refs_peek).unwrap_or_default();
    if let Some(d) = address_lack(data, &peek) {
        return d;
    }
    if let Err(d) = addresses_seen(data, verb, &peek) {
        return d;
    }
    if let Err(d) = known(&arts.state, &unit, label) {
        return d;
    }
    if let Err(d) = open(&arts.state, &unit, label) {
        return d;
    }
    let mut backlog = arts.backlog;
    if backlog.find_task(&job.slug).is_ok() {
        return Decision::Refused(Refusal::new(
            label,
            ERR_ENTITY_EXISTS,
            &q_join(&[
                b"task '",
                &job.slug,
                b"' already exists in unit '",
                unit.as_bytes(),
                b"'",
            ]),
        ));
    }
    let objective = match need(label, b"objective", job.objective.as_ref()) {
        Ok(v) => v.to_vec(),
        Err(d) => return d,
    };
    if let Err(d) = oneline(label, b"objective", &objective) {
        return d;
    }
    let description = job.description.clone().map(|v| nb(&v));
    let criteria = job.criteria.clone().map(|v| nb(&v));
    let details = job.details.clone().map(|v| nb(&v));
    for (name, v) in [
        (b"desc".as_slice(), description.as_deref()),
        (b"criteria", criteria.as_deref()),
        (b"details", details.as_deref()),
    ] {
        if let Err(d) = nocr(label, name, v) {
            return d;
        }
    }
    let refs = match job.refs.as_ref() {
        None => Vec::new(),
        Some(r) => match refs_read(label, b"refs", r) {
            Ok(v) => v,
            Err(d) => return d,
        },
    };
    for r in &refs {
        if let Err(d) = oneline(label, b"refs element", r) {
            return d;
        }
    }
    if let Err(d) = refs_check(label, &refs) {
        return d;
    }
    let it = Item {
        kind: Some(Kind::Task),
        slug: Some(job.slug.clone()),
        status: Some(b"TODO".to_vec()),
        objective: Some(objective),
        refs,
        desc: description,
        crit: criteria,
        det: details,
        ..Default::default()
    };
    append_item(
        &mut backlog,
        BlockKind::Backlog,
        &item_text(&it, None),
        false,
    );
    let plan = Plan::write(vec![put_backlog(&unit, &backlog)]);
    plan_write(plan, landing_hook(&unit, b"add", &job.slug))
}

pub fn answer_add(job: &Add, _data: &Data, plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landed(landing) {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    Some(Answer::Task {
        task: planned_task(plan, &unit, &job.slug)?,
        unit,
        shape: TaskShape::Full,
    })
}

// ---------------------------------------------------------------- update

pub fn decide_update(job: &Update, data: &Data) -> Decision {
    let label = Label::Function(Function::TaskUpdate);
    if let Err(d) = present_unit(&job.unit, label) {
        return d;
    }
    if let Err(d) = present_slug(&job.slug, label) {
        return d;
    }
    let unit = match unit_of(&job.unit, label) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let arts = match fetch(data, &unit, &[Part::backlog()], label) {
        Ok(a) => a,
        Err(d) => return d,
    };
    if job.refs.is_some() {
        let verb = Label::Verb(crate::contract::TaskVerb::Update);
        let peek = job.refs.as_ref().map(refs_peek).unwrap_or_default();
        if let Some(d) = address_lack(data, &peek) {
            return d;
        }
        if let Err(d) = addresses_seen(data, verb, &peek) {
            return d;
        }
    }
    if let Err(d) = known(&arts.state, &unit, label) {
        return d;
    }
    if let Err(d) = open(&arts.state, &unit, label) {
        return d;
    }
    let mut backlog = arts.backlog;
    let i = match backlog.find_task(&job.slug) {
        Ok(i) => i,
        Err(_) => {
            return Decision::Refused(Refusal::missing(label, b"task", &job.slug, unit.as_bytes()))
        }
    };
    if let Some(ob) = &job.objective {
        if let Err(d) = oneline(label, b"objective", ob) {
            return d;
        }
    }
    let refs: Option<Vec<Vec<u8>>> = match job.refs.as_ref() {
        None => None,
        Some(r) => match refs_read(label, b"refs", r) {
            Ok(v) => Some(v),
            Err(d) => return d,
        },
    };
    if let Some(rs) = &refs {
        for r in rs {
            if let Err(d) = oneline(label, b"refs element", r) {
                return d;
            }
        }
    }
    for (name, v) in [
        (b"desc".as_slice(), job.description.as_deref()),
        (b"criteria", job.criteria.as_deref()),
        (b"details", job.details.as_deref()),
    ] {
        if let Err(d) = nocr(label, name, v) {
            return d;
        }
    }
    let Some(art) = backlog.items.get_mut(i) else {
        return Decision::Refused(Refusal::missing(label, b"task", &job.slug, unit.as_bytes()));
    };
    if let Some(ob) = &job.objective {
        art.objective = Some(ob.clone());
    }
    if let Some(rs) = refs {
        art.refs = rs;
    }
    if let Some(v) = &job.description {
        art.desc = Some(nb(v));
    }
    if let Some(v) = &job.criteria {
        art.crit = Some(nb(v));
    }
    if let Some(v) = &job.details {
        art.det = Some(nb(v));
    }
    rewrite_item(&mut backlog, BlockKind::Backlog, i);
    let plan = Plan::write(vec![put_backlog(&unit, &backlog)]);
    Decision::Planned(plan)
}

pub fn answer_update(job: &Update, _data: &Data, plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landed(landing) {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    Some(Answer::Task {
        task: planned_task(plan, &unit, &job.slug)?,
        unit,
        shape: TaskShape::Full,
    })
}

// ---------------------------------------------------------------- start and reopen

fn decide_move(
    job: &Move,
    data: &Data,
    label: Label,
    new: &[u8],
    allowed: &[&[u8]],
    verb: &[u8],
    act: &'static [u8],
) -> Decision {
    if let Err(d) = present_unit(&job.unit, label) {
        return d;
    }
    if let Err(d) = present_slug(&job.slug, label) {
        return d;
    }
    let unit = match unit_of(&job.unit, label) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let arts = match fetch(data, &unit, &[Part::backlog()], label) {
        Ok(a) => a,
        Err(d) => return d,
    };
    if let Err(d) = known(&arts.state, &unit, label) {
        return d;
    }
    if let Err(d) = open(&arts.state, &unit, label) {
        return d;
    }
    let mut backlog = arts.backlog;
    let i = match backlog.find_task(&job.slug) {
        Ok(i) => i,
        Err(_) => {
            return Decision::Refused(Refusal::missing(label, b"task", &job.slug, unit.as_bytes()))
        }
    };
    let Some(art) = backlog.items.get(i) else {
        return Decision::Refused(Refusal::missing(label, b"task", &job.slug, unit.as_bytes()));
    };
    let cur = art.status().to_vec();
    if !allowed.contains(&cur.as_slice()) {
        return Decision::Refused(Refusal::transition(label, &job.slug, &cur, allowed, verb));
    }
    if let Some(art) = backlog.items.get_mut(i) {
        art.status = Some(new.to_vec());
    }
    rewrite_item(&mut backlog, BlockKind::Backlog, i);
    let plan = Plan::write(vec![put_backlog(&unit, &backlog)]);
    plan_write(plan, landing_hook(&unit, act, &job.slug))
}

pub fn decide_start(job: &Move, data: &Data) -> Decision {
    decide_move(
        job,
        data,
        Label::Function(Function::TaskStart),
        b"IN_PROGRESS",
        &[b"TODO"],
        b"task.start",
        b"start",
    )
}

pub fn answer_start(job: &Move, _data: &Data, plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landed(landing) {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    Some(Answer::Task {
        task: planned_task(plan, &unit, &job.slug)?,
        unit,
        shape: TaskShape::Item,
    })
}

pub fn decide_reopen(job: &Move, data: &Data) -> Decision {
    decide_move(
        job,
        data,
        Label::Function(Function::TaskReopen),
        b"TODO",
        &[b"IN_PROGRESS", b"DONE"],
        b"task.reopen",
        b"reopen",
    )
}

pub fn answer_reopen(job: &Move, _data: &Data, plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landed(landing) {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    Some(Answer::Task {
        task: planned_task(plan, &unit, &job.slug)?,
        unit,
        shape: TaskShape::Item,
    })
}

// ---------------------------------------------------------------- complete

pub fn decide_complete(job: &Complete, data: &Data) -> Decision {
    let label = Label::Function(Function::TaskComplete);
    if let Err(d) = present_unit(&job.unit, label) {
        return d;
    }
    if let Err(d) = present_slug(&job.slug, label) {
        return d;
    }
    let unit = match unit_of(&job.unit, label) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let arts = match fetch(data, &unit, &[Part::backlog(), Part::journal()], label) {
        Ok(a) => a,
        Err(d) => return d,
    };
    if let Err(d) = known(&arts.state, &unit, label) {
        return d;
    }
    if let Err(d) = open(&arts.state, &unit, label) {
        return d;
    }
    let mut backlog = arts.backlog;
    let mut journal = arts.journal;
    let i = match backlog.find_task(&job.slug) {
        Ok(i) => i,
        Err(_) => {
            return Decision::Refused(Refusal::missing(label, b"task", &job.slug, unit.as_bytes()))
        }
    };
    let Some(art) = backlog.items.get(i) else {
        return Decision::Refused(Refusal::missing(label, b"task", &job.slug, unit.as_bytes()));
    };
    let cur = art.status().to_vec();
    if cur != b"TODO" && cur != b"IN_PROGRESS" {
        return Decision::Refused(Refusal::transition(
            label,
            &job.slug,
            &cur,
            &[b"TODO", b"IN_PROGRESS"],
            b"task.complete",
        ));
    }
    let evidence = match need(label, b"evidence", job.evidence.as_ref()) {
        Ok(v) => v.to_vec(),
        Err(d) => return d,
    };
    let date = match need(label, b"date", job.date.as_ref()) {
        Ok(v) => v.to_vec(),
        Err(d) => return d,
    };
    if let Err(d) = oneline(label, b"evidence", &evidence) {
        return d;
    }
    if !is_date(&date) {
        return Decision::Refused(Refusal::new(
            label,
            ERR_INVALID_ARGUMENT,
            b"date takes YYYY-MM-DD",
        ));
    }
    if let Some(art) = backlog.items.get_mut(i) {
        art.status = Some(b"DONE".to_vec());
    }
    rewrite_item(&mut backlog, BlockKind::Backlog, i);
    let what = q_join(&[b"backlog/", &job.slug, b": DONE (", &evidence, b")"]);
    let base = q_join(&[&date, b"-", &job.slug, b"-completed"]);
    if let Err(d) = receipt(&mut journal, &arts.state, label, &what, &base) {
        return d;
    }
    let plan = Plan::write(vec![
        put_backlog(&unit, &backlog),
        put_journal(&unit, &journal),
    ]);
    plan_write(plan, landing_hook(&unit, b"complete", &job.slug))
}

pub fn answer_complete(
    job: &Complete,
    _data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landed(landing) {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    let journal_bytes = plan.put(&Key::unit_part(&unit, &Part::journal()))?;
    let journal = Art::value(true, journal_bytes, Some(BlockKind::Journal));
    let at = journal.items.len().checked_sub(1)?;
    Some(Answer::TaskCompleted {
        task: planned_task(plan, &unit, &job.slug)?,
        unit,
        receipt: Entry::of(&journal, at)?,
    })
}

// ---------------------------------------------------------------- drop

pub fn decide_drop(job: &Drop, data: &Data) -> Decision {
    let label = Label::Function(Function::TaskDrop);
    if let Err(d) = present_unit(&job.unit, label) {
        return d;
    }
    if let Err(d) = present_slug(&job.slug, label) {
        return d;
    }
    let unit = match unit_of(&job.unit, label) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let arts = match fetch(data, &unit, &[Part::backlog(), Part::journal()], label) {
        Ok(a) => a,
        Err(d) => return d,
    };
    if let Err(d) = known(&arts.state, &unit, label) {
        return d;
    }
    if let Err(d) = open(&arts.state, &unit, label) {
        return d;
    }
    let mut backlog = arts.backlog;
    let mut journal = arts.journal;
    let i = match backlog.find_task(&job.slug) {
        Ok(i) => i,
        Err(_) => {
            return Decision::Refused(Refusal::missing(label, b"task", &job.slug, unit.as_bytes()))
        }
    };
    let Some(art) = backlog.items.get(i) else {
        return Decision::Refused(Refusal::missing(label, b"task", &job.slug, unit.as_bytes()));
    };
    if art.status() == b"IN_PROGRESS" {
        return Decision::Refused(Refusal::new(
            label,
            ERR_INVALID_TRANSITION,
            &q_join(&[
                b"task '",
                &job.slug,
                b"' is IN_PROGRESS; task.drop moves only from TODO or DONE; reopen an IN_PROGRESS task before dropping it",
            ]),
        ));
    }
    let date = match need(label, b"date", job.date.as_ref()) {
        Ok(v) => v.to_vec(),
        Err(d) => return d,
    };
    if !is_date(&date) {
        return Decision::Refused(Refusal::new(
            label,
            ERR_INVALID_ARGUMENT,
            b"date takes YYYY-MM-DD",
        ));
    }
    let reason = job
        .reason
        .clone()
        .unwrap_or_else(|| b"task dropped".to_vec());
    if let Err(d) = oneline(label, b"reason", &reason) {
        return d;
    }
    drop_item(&mut backlog, BlockKind::Backlog, i);
    let what = q_join(&[b"backlog/", &job.slug, b": DROPPED (", &reason, b")"]);
    let base = q_join(&[&date, b"-", &job.slug, b"-dropped"]);
    if let Err(d) = receipt(&mut journal, &arts.state, label, &what, &base) {
        return d;
    }
    let plan = Plan::write(vec![
        put_backlog(&unit, &backlog),
        put_journal(&unit, &journal),
    ]);
    plan_write(plan, landing_hook(&unit, b"drop", &job.slug))
}

pub fn answer_drop(job: &Drop, _data: &Data, plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landed(landing) {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    let journal_bytes = plan.put(&Key::unit_part(&unit, &Part::journal()))?;
    let journal = Art::value(true, journal_bytes, Some(BlockKind::Journal));
    let at = journal.items.len().checked_sub(1)?;
    Some(Answer::TaskDropped {
        unit,
        slug: job.slug.clone(),
        receipt: Entry::of(&journal, at)?,
    })
}

// ---------------------------------------------------------------- list

pub fn decide_list(job: &List, data: &Data) -> Decision {
    let label = Label::Function(Function::TaskList);
    if let Err(d) = present_unit(&job.unit, label) {
        return d;
    }
    let st = job.status.as_slice();
    if !matches!(st, b"TODO" | b"IN_PROGRESS" | b"DONE" | b"all") {
        return Decision::Refused(Refusal::new(
            label,
            ERR_INVALID_ARGUMENT,
            &q_join(&[
                b"task.list takes TODO, IN_PROGRESS, DONE, or all: '",
                st,
                b"'",
            ]),
        ));
    }
    let unit = match unit_of(&job.unit, label) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let arts = match fetch(data, &unit, &[Part::backlog()], label) {
        Ok(a) => a,
        Err(d) => return d,
    };
    if let Err(d) = known(&arts.state, &unit, label) {
        return d;
    }
    Decision::Planned(Plan::read())
}

pub fn answer_list(job: &List, data: &Data, _plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landed(landing) {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    let backlog = parse(data, &unit, &Part::backlog(), Some(BlockKind::Backlog));
    let mut tasks = Vec::new();
    for (i, it) in backlog.items.iter().enumerate() {
        if it.kind() != Kind::Task
            || !(job.status == b"all" || it.status() == job.status.as_slice())
        {
            continue;
        }
        if let Some(t) = Task::of(&backlog, i) {
            tasks.push(t);
        }
    }
    Some(Answer::TaskList { unit, tasks })
}

// ---------------------------------------------------------------- show

pub fn decide_show(job: &Show, data: &Data) -> Decision {
    let label = Label::Function(Function::TaskGet);
    if let Err(d) = present_unit(&job.unit, label) {
        return d;
    }
    if let Err(d) = present_slug(&job.slug, label) {
        return d;
    }
    if !crate::contract::ident_valid(&job.slug) {
        return Decision::Refused(Refusal::new(
            label,
            ERR_INVALID_ARGUMENT,
            &q_join(&[b"malformed task slug '", &job.slug, b"'"]),
        ));
    }
    let unit = match unit_of(&job.unit, label) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let arts = match fetch(data, &unit, &[Part::backlog()], label) {
        Ok(a) => a,
        Err(d) => return d,
    };
    if let Err(d) = known(&arts.state, &unit, label) {
        return d;
    }
    if arts.backlog.find_task(&job.slug).is_err() {
        return Decision::Refused(Refusal::missing(label, b"task", &job.slug, unit.as_bytes()));
    }
    Decision::Planned(Plan::read())
}

pub fn answer_show(job: &Show, data: &Data, _plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landed(landing) {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    Some(Answer::Task {
        task: fetched_task(data, &unit, &job.slug)?,
        unit,
        shape: TaskShape::Full,
    })
}
