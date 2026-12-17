//! The load's selection and its page plan: the read job's decide over the unit's fetched parts,
//! the typed answer that says which task loads as one line, which block is compact, which finding
//! is left out, which live receipt is short, and the counts the footers need, and the pure page
//! split over the view's tagged lines. The words stay the app's; the wire and the stored text are
//! the core's. Nothing here reads a file, the clock, the environment or a stream.

use std::collections::{HashMap, HashSet};

use crate::contract::{
    ident_valid, Answer, Bytes, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing, Part,
    Plan, ReadCall, Refusal, RefusalKind, Unit, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
};
use crate::job::{Load, LoadRefs};
use crate::model::{
    backlog_json, board_json, knowledge_json, state_json, Art, BlockKind, Kind, State,
};
use crate::text::{jbool, jstr, q_join};

/// How many tasks' latest completion receipts a load keeps whole; every other receipt shortens
/// to one line. The constant three, whatever the configuration holds.
const RECEIPT_COUNT: usize = 3;

/// A page ends only before the block whose addition would pass the line target or the byte
/// budget, whatever section that block belongs to; a page always holds its first block whole,
/// and a block never splits across pages.
pub const LINE_TARGET: usize = 500;
pub const BYTE_BUDGET: usize = 40960;

/// One unit's artifacts as the load reads them: the state, the three block parts it renders, each
/// absent when the store held none.
#[derive(Clone, Debug)]
pub struct Arts {
    pub state: Art,
    pub backlog: Art,
    pub knowledge: Art,
    pub journal: Art,
}

/// One reference unit's artifacts: the state that decides whether it is present, and the parts the
/// load renders beside it. Absent when the store held no state for the unit.
#[derive(Clone, Debug)]
pub struct RefArts {
    pub unit: Bytes,
    pub present: bool,
    pub backlog: Art,
    pub knowledge: Art,
    pub journal: Art,
}

impl RefArts {
    fn absent(unit: &[u8]) -> RefArts {
        RefArts {
            unit: unit.to_vec(),
            present: false,
            backlog: Art::absent(),
            knowledge: Art::absent(),
            journal: Art::absent(),
        }
    }
}

/// One task's load form: the whole block, the compact cut of a finished block, or the one line a
/// finished task with a one-line objective loads as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskForm {
    Whole,
    Compact,
    OneLine,
}

/// One backlog task's pick, by the item's ordinal in the backlog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskPick {
    pub ordinal: usize,
    pub form: TaskForm,
}

/// One finding's load form: printed whole, or left out because a successor names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingForm {
    Whole,
    LeftOut,
}

/// One finding's pick, by the item's ordinal in the knowledge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindingPick {
    pub ordinal: usize,
    pub form: FindingForm,
}

/// One live entry's load form: the whole entry, or the one-line completion receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryForm {
    Whole,
    Receipt,
}

/// One live entry's pick, by its ordinal among the live entries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryPick {
    pub ordinal: usize,
    pub form: EntryForm,
}

/// The counts the load's footers need: the one-line finished tasks, the findings left out, and the
/// receipts shortened.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoadCounts {
    pub done: usize,
    pub left_out: usize,
    pub older: usize,
}

/// One reference unit's picks: its findings and live entries and their counts. The reference
/// units' backlogs are fetched as today and never rendered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefPick {
    pub unit: Bytes,
    pub present: bool,
    pub findings: Vec<FindingPick>,
    pub entries: Vec<EntryPick>,
    pub counts: LoadCounts,
}

/// The load's selection as data: every pick the view applies, the counts its footers print, the
/// repos its write scope line carries, and the reference units' picks in the answer's order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub tasks: Vec<TaskPick>,
    pub findings: Vec<FindingPick>,
    pub entries: Vec<EntryPick>,
    pub counts: LoadCounts,
    pub refs: Vec<RefPick>,
    pub repos: Bytes,
}

/// The one line's task slug: a live completion receipt's WHAT is `backlog/<task-slug>: DONE
/// (<evidence>)` on one line; answers the task slug, never the entry's.
fn receipt_task(it: &crate::model::Item) -> Option<Bytes> {
    if it.closed_by != 0 {
        return None;
    }
    let what = it.what.as_deref()?;
    if what.contains(&b'\n') {
        return None;
    }
    let rest = what.strip_prefix(b"backlog/")?;
    let at = rest.windows(8).position(|w| w == b": DONE (")?;
    if at == 0 || !what.ends_with(b")") {
        return None;
    }
    Some(rest.get(..at).unwrap_or_default().to_vec())
}

/// The findings' picks over one knowledge: every finding whole unless a successor names it.
fn finding_picks(knowledge: &Art) -> (Vec<FindingPick>, usize) {
    let mut picks = Vec::new();
    let mut left_out = 0;
    for (i, it) in knowledge.items.iter().enumerate() {
        if it.kind() != Kind::Finding {
            continue;
        }
        let form = if knowledge.successor(it.name()).is_some() {
            left_out += 1;
            FindingForm::LeftOut
        } else {
            FindingForm::Whole
        };
        picks.push(FindingPick {
            ordinal: i + 1,
            form,
        });
    }
    (picks, left_out)
}

/// The live entries' picks over one journal: the newest three tasks' latest completion receipts
/// whole, every other receipt one line; the rest whole. Answers the picks by live ordinal and the
/// shortened receipts' count.
fn entry_picks(journal: &Art) -> (Vec<EntryPick>, usize) {
    let live: Vec<&crate::model::Item> = journal
        .items
        .iter()
        .filter(|it| it.kind() == Kind::Entry && it.closed_by == 0)
        .collect();
    let mut latest: HashMap<Bytes, usize> = HashMap::new();
    for (i, it) in live.iter().enumerate() {
        if let Some(slug) = receipt_task(it) {
            latest.insert(slug, i + 1);
        }
    }
    let mut pos: Vec<usize> = latest.into_values().collect();
    pos.sort_unstable_by(|a, b| b.cmp(a));
    let whole: HashSet<usize> = pos.into_iter().take(RECEIPT_COUNT).collect();
    let mut picks = Vec::new();
    let mut older = 0;
    for (i, it) in live.iter().enumerate() {
        let ordinal = i + 1;
        let form = if receipt_task(it).is_some() && !whole.contains(&ordinal) {
            older += 1;
            EntryForm::Receipt
        } else {
            EntryForm::Whole
        };
        picks.push(EntryPick { ordinal, form });
    }
    (picks, older)
}

/// One reference unit's picks.
fn ref_pick(r: &RefArts) -> RefPick {
    let (findings, left_out) = finding_picks(&r.knowledge);
    let (entries, older) = entry_picks(&r.journal);
    RefPick {
        unit: r.unit.clone(),
        present: r.present,
        findings,
        entries,
        counts: LoadCounts {
            done: 0,
            left_out,
            older,
        },
    }
}

/// A unit's parts joined by a separator, the write scope line's repos.
fn joined(parts: &[Bytes], sep: &[u8]) -> Bytes {
    let mut o = Vec::new();
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            o.extend_from_slice(sep);
        }
        o.extend_from_slice(p);
    }
    o
}

/// The load's selection over one unit's parts and its reference units' parts.
pub fn select(arts: &Arts, refs: &[RefArts]) -> Selection {
    let state = State::from_art(&arts.state);
    let mut tasks = Vec::new();
    let mut done = 0;
    for (i, it) in arts.backlog.items.iter().enumerate() {
        if it.kind() != Kind::Task {
            continue;
        }
        let form = if it.status() == b"DONE" {
            if it.head_text.is_none()
                && !it.objective.as_deref().unwrap_or_default().contains(&b'\n')
            {
                done += 1;
                TaskForm::OneLine
            } else {
                TaskForm::Compact
            }
        } else {
            TaskForm::Whole
        };
        tasks.push(TaskPick {
            ordinal: i + 1,
            form,
        });
    }
    let (findings, left_out) = finding_picks(&arts.knowledge);
    let (entries, older) = entry_picks(&arts.journal);
    Selection {
        tasks,
        findings,
        entries,
        counts: LoadCounts {
            done,
            left_out,
            older,
        },
        refs: refs.iter().map(ref_pick).collect(),
        repos: joined(&state.repos, b", "),
    }
}

/// What the load's wire assembly needs from one artifact: its bytes, or its recorded absence.
fn art_of(v: Option<&[u8]>, block: Option<BlockKind>) -> Art {
    match v {
        Some(b) => Art::value(true, b, block),
        None => Art::absent(),
    }
}

/// The keys a unit's named parts stand under, in the asked order.
fn part_keys(unit: &Unit, parts: &[Part]) -> Vec<Key> {
    parts.iter().map(|p| Key::unit_part(unit, p)).collect()
}

/// How many times a decision has asked for exactly this group.
fn asked(data: &Data, keys: &[Key]) -> usize {
    data.asks()
        .iter()
        .filter(|a| matches!(a, crate::contract::Ask::Group { keys: k, .. } if k == keys))
        .count()
}

/// One group's answer, asked until the decision has its `need`th answer for it: a lack while the
/// group is unanswered, the values in the asked order, or the storage's refusal as values. Today's
/// fallback reads a group it already asked once more, so a decision names that repeat with `need`.
fn ask_group(
    data: &Data,
    keys: &[Key],
    function: Function,
    need: usize,
) -> Result<Vec<Option<Bytes>>, Decision> {
    if asked(data, keys) < need {
        return Err(Decision::Lacked(Lacked::Group {
            keys: keys.to_vec(),
        }));
    }
    match data.group(keys) {
        Some(GroupAnswer::Keys(v)) => Ok(v.clone()),
        Some(GroupAnswer::Failed(f)) => Err(Decision::refused(Refusal::unreadable(
            function,
            ReadCall::Get,
            f.clone(),
        ))),
        None => Err(Decision::Lacked(Lacked::Group {
            keys: keys.to_vec(),
        })),
    }
}

fn unit_of(raw: &[u8], function: Function) -> Result<Unit, Decision> {
    Unit::new(raw).map_err(|_| {
        Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MalformedUnit { unit: raw.to_vec() },
        ))
    })
}

fn unit_not_found(function: Function, unit: &[u8]) -> Decision {
    Decision::refused(Refusal::new(
        function,
        ERR_ENTITY_NOT_FOUND,
        RefusalKind::UnitNotFound {
            unit: unit.to_vec(),
        },
    ))
}

/// The main load's state, asked as one group; a failed call is read once more, as today's
/// `fetch_unit` fallback did before its unit-not-found check.
fn main_state(data: &Data, unit: &Unit, function: Function) -> Result<Option<Bytes>, Decision> {
    let keys = vec![Key::unit_part(unit, &Part::state())];
    let vals = match ask_group(data, &keys, function, 1) {
        Ok(v) => v,
        Err(Decision::Refused(_)) => ask_group(data, &keys, function, 2)?,
        Err(d) => return Err(d),
    };
    Ok(vals.first().cloned().flatten())
}

/// One state, asked once, as a reference unit's first read and a bootstrap's join check read it.
fn one_state(data: &Data, unit: &Unit, function: Function) -> Result<Option<Bytes>, Decision> {
    let keys = vec![Key::unit_part(unit, &Part::state())];
    let vals = ask_group(data, &keys, function, 1)?;
    Ok(vals.first().cloned().flatten())
}

/// The state read once more, as today's `fetch_unit` fallback read it after a failed parts group.
fn state_again(data: &Data, unit: &Unit, function: Function) -> Result<Option<Bytes>, Decision> {
    let keys = vec![Key::unit_part(unit, &Part::state())];
    let vals = ask_group(data, &keys, function, 2)?;
    Ok(vals.first().cloned().flatten())
}

/// One group of a unit's parts, in the asked order, and whether each was present.
fn parts_group(
    data: &Data,
    unit: &Unit,
    parts: &[Part],
    function: Function,
) -> Result<Vec<Option<Bytes>>, Decision> {
    let keys = part_keys(unit, parts);
    ask_group(data, &keys, function, 1)
}

/// The four keys of a reference unit's read and fallback.
fn ref_parts() -> Vec<Part> {
    vec![
        Part::state(),
        Part::backlog(),
        Part::knowledge(),
        Part::journal(),
    ]
}

/// The four values a reference unit's read answers: the state that decides presence and the three
/// parts the load renders.
struct RefValues {
    state: Option<Bytes>,
    backlog: Option<Bytes>,
    knowledge: Option<Bytes>,
    journal: Option<Bytes>,
}

/// A reference unit's parts after its state read: the four-key group first, then, when that call
/// failed, the state and each part alone, as today's `fetch_unit` fallback read them.
fn ref_arts_after_group(
    data: &Data,
    unit: &Unit,
    function: Function,
) -> Result<RefValues, Decision> {
    let parts = ref_parts();
    let keys = part_keys(unit, &parts);
    match data.group(&keys) {
        Some(GroupAnswer::Keys(v)) => Ok(RefValues {
            state: v.first().cloned().flatten(),
            backlog: v.get(1).cloned().flatten(),
            knowledge: v.get(2).cloned().flatten(),
            journal: v.get(3).cloned().flatten(),
        }),
        Some(GroupAnswer::Failed(_)) => {
            let state = state_again(data, unit, function)?;
            let backlog = parts_group(data, unit, &[Part::backlog()], function)?;
            let knowledge = parts_group(data, unit, &[Part::knowledge()], function)?;
            let journal = parts_group(data, unit, &[Part::journal()], function)?;
            Ok(RefValues {
                state,
                backlog: backlog.first().cloned().flatten(),
                knowledge: knowledge.first().cloned().flatten(),
                journal: journal.first().cloned().flatten(),
            })
        }
        None => Err(Decision::Lacked(Lacked::Group { keys })),
    }
}

/// A reference unit's raw values: its name and the four fetched values, unparsed until the answer
/// builds the arts.
struct RawRef {
    unit: Bytes,
    values: RefValues,
}

/// The main load's raw fetched bytes: the state, the three block parts, and each reference unit's
/// raw values, in today's read order. Deciding keeps the block bytes raw; the answer parses each
/// artifact once.
struct RawMain {
    unit: Unit,
    state: Bytes,
    backlog: Option<Bytes>,
    knowledge: Option<Bytes>,
    journal: Option<Bytes>,
    refs: Vec<RawRef>,
}

/// A reference unit's artifacts from its four values.
fn ref_arts(unit: &[u8], v: RefValues) -> RefArts {
    if v.state.is_none() {
        return RefArts::absent(unit);
    }
    RefArts {
        unit: unit.to_vec(),
        present: true,
        backlog: art_of(v.backlog.as_deref(), Some(BlockKind::Backlog)),
        knowledge: art_of(v.knowledge.as_deref(), Some(BlockKind::Knowledge)),
        journal: art_of(v.journal.as_deref(), Some(BlockKind::Journal)),
    }
}

/// The main load's raw parts, parsed once for the answer: every artifact's bytes become its art
/// here, and the reference units' present states decide their presence.
fn parsed_main(raw: RawMain) -> (Unit, Arts, Vec<RefArts>) {
    let state = Art::value(true, &raw.state, None);
    let arts = Arts {
        state,
        backlog: art_of(raw.backlog.as_deref(), Some(BlockKind::Backlog)),
        knowledge: art_of(raw.knowledge.as_deref(), Some(BlockKind::Knowledge)),
        journal: art_of(raw.journal.as_deref(), Some(BlockKind::Journal)),
    };
    let refs = raw
        .refs
        .into_iter()
        .map(|r| ref_arts(&r.unit, r.values))
        .collect();
    (raw.unit, arts, refs)
}

/// The refs form's raw units parsed once for the answer.
fn parsed_refs(raw: Vec<RawRef>) -> Vec<RefArts> {
    raw.into_iter()
        .map(|r| ref_arts(&r.unit, r.values))
        .collect()
}

/// The main load's fetched parts, kept raw while deciding: the state, the three block parts, and
/// each reference unit's parts, in today's read order.
fn fetch_main(job: &Load, data: &Data) -> Result<RawMain, Decision> {
    let function = Function::SessionLoad;
    if job.unit.is_empty() {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        )));
    }
    let unit = unit_of(&job.unit, function)?;
    let Some(state_bytes) = main_state(data, &unit, function)? else {
        return Err(unit_not_found(function, unit.as_bytes()));
    };
    let parts = [Part::backlog(), Part::knowledge(), Part::journal()];
    let vals = parts_group(data, &unit, &parts, function)?;
    let backlog = vals.first().cloned().flatten();
    let knowledge = vals.get(1).cloned().flatten();
    let journal = vals.get(2).cloned().flatten();
    let refs_list = State::from_art(&Art::value(true, &state_bytes, None))
        .ref_sessions
        .unwrap_or_default();
    let mut refs = Vec::new();
    for r in refs_list {
        if !ident_valid(&r) || r == unit.as_bytes() {
            continue;
        }
        let Ok(ru) = Unit::new(&r) else {
            continue;
        };
        let Some(_) = one_state(data, &ru, function)? else {
            refs.push(RawRef {
                unit: r,
                values: RefValues {
                    state: None,
                    backlog: None,
                    knowledge: None,
                    journal: None,
                },
            });
            continue;
        };
        let rv = ref_arts_after_group(data, &ru, function)?;
        refs.push(RawRef {
            unit: r,
            values: rv,
        });
    }
    Ok(RawMain {
        unit,
        state: state_bytes,
        backlog,
        knowledge,
        journal,
        refs,
    })
}

/// The refs form's fetched parts, kept raw while deciding: every unit's state first, then every
/// unit's parts, as today's `session.refload` read them.
fn fetch_refs(job: &LoadRefs, data: &Data) -> Result<Vec<RawRef>, Decision> {
    let function = Function::SessionRefLoad;
    if job.units.is_empty() {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        )));
    }
    let mut units = Vec::new();
    for u in &job.units {
        units.push(unit_of(u, function)?);
    }
    let mut held = Vec::new();
    for unit in &units {
        if one_state(data, unit, function)?.is_none() {
            return Err(unit_not_found(function, unit.as_bytes()));
        }
        held.push(unit.clone());
    }
    let mut refs = Vec::new();
    for unit in &held {
        let rv = ref_arts_after_group(data, unit, function)?;
        refs.push(RawRef {
            unit: unit.as_bytes().to_vec(),
            values: rv,
        });
    }
    Ok(refs)
}

/// The load's decision: a read job's plan, no write and no turn, after the fetch's lacks.
pub fn decide_load(job: &Load, data: &Data) -> Decision {
    match fetch_main(job, data) {
        Ok(_) => Decision::Planned(Plan::read()),
        Err(d) => d,
    }
}

/// The load's answer: the selection and the session.load wire over the fetched parts.
pub fn answer_load(job: &Load, data: &Data, _plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let raw = fetch_main(job, data).ok()?;
    let (unit, arts, refs) = parsed_main(raw);
    let bytes = wire(unit.as_bytes(), &arts, &refs);
    Some(Answer::Loaded {
        unit,
        wire: bytes,
        selection: select(&arts, &refs),
    })
}

/// The refs form's decision: a read job's plan after the fetch's lacks.
pub fn decide_load_refs(job: &LoadRefs, data: &Data) -> Decision {
    match fetch_refs(job, data) {
        Ok(_) => Decision::Planned(Plan::read()),
        Err(d) => d,
    }
}

/// The refs form's answer: the reference units' picks and the session.refload wire.
pub fn answer_load_refs(
    job: &LoadRefs,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let refs = parsed_refs(fetch_refs(job, data).ok()?);
    let selection = Selection {
        refs: refs.iter().map(ref_pick).collect(),
        ..Selection::default()
    };
    Some(Answer::RefLoaded {
        wire: refs_wire(&refs),
        selection,
    })
}

/// One reference unit's wire object, as `session.refload` printed it.
fn ref_wire(r: &RefArts) -> Bytes {
    let mut o = q_join(&[
        b"{\"unit\":",
        &jstr(&r.unit),
        b",\"present\":",
        jbool(r.present),
    ]);
    if !r.present {
        o.extend_from_slice(b",\"knowledge\":null,\"board\":null}");
        return o;
    }
    o.extend_from_slice(b",\"knowledge\":");
    o.extend_from_slice(&knowledge_json(&r.knowledge));
    o.extend_from_slice(b",\"board\":");
    if r.journal.present {
        o.extend_from_slice(&board_json(&r.unit, &r.backlog, &r.journal, false));
    } else {
        o.extend_from_slice(b"null");
    }
    o.push(b'}');
    o
}

/// The refs form's wire: every reference unit's object in the asked order.
pub fn refs_wire(refs: &[RefArts]) -> Bytes {
    let mut o = b"{\"refs\":[".to_vec();
    for (i, r) in refs.iter().enumerate() {
        if i > 0 {
            o.push(b',');
        }
        o.extend_from_slice(&ref_wire(r));
    }
    o.extend_from_slice(b"]}");
    o
}

/// The main load's wire, the record's data protocol bytes: the state, the three parts, the
/// derived board, and each reference unit's object, as `session.load` printed them.
pub fn wire(unit: &[u8], arts: &Arts, refs: &[RefArts]) -> Bytes {
    let state = State::from_art(&arts.state);
    let mut o = q_join(&[
        b"{\"unit\":",
        &jstr(unit),
        b",\"state\":",
        &state_json(unit, &state),
        b",\"backlog\":",
        &backlog_json(&arts.backlog),
        b",\"knowledge\":",
        &knowledge_json(&arts.knowledge),
        b",\"board\":",
    ]);
    if arts.journal.present {
        o.extend_from_slice(&board_json(unit, &arts.backlog, &arts.journal, false));
    } else {
        o.extend_from_slice(b"null");
    }
    o.extend_from_slice(b",\"refs\":[");
    for (i, r) in refs.iter().enumerate() {
        if i > 0 {
            o.push(b',');
        }
        o.extend_from_slice(&ref_wire(r));
    }
    o.extend_from_slice(b"]}");
    o
}

/// One section's span in the view's tagged text and the pages it lies on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionSpan {
    pub name: Bytes,
    pub first: usize,
    pub last: usize,
    pub from: usize,
    pub to: usize,
}

/// One page's line range and the section its first line belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageSpan {
    pub first: usize,
    pub last: usize,
    pub section: Bytes,
}

/// The load's page plan: the text lines, the sections and their page spans, and the pages.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PagePlan {
    pub lines: Vec<Bytes>,
    pub sections: Vec<SectionSpan>,
    pub pages: Vec<PageSpan>,
}

impl PagePlan {
    pub fn total(&self) -> usize {
        self.lines.len()
    }
    pub fn count(&self) -> usize {
        self.pages.len()
    }
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
    /// The page a line lies on, 0 when the plan holds no page for it.
    pub fn page_of(&self, line: usize) -> usize {
        self.pages
            .iter()
            .position(|p| line >= p.first && line <= p.last)
            .map_or(0, |i| i + 1)
    }
}

/// The page plan over the view's tagged lines, each `section\ttext`, a block starting at a
/// section's first line or at an `@entry`, `@finding`, `@task`, or `@anchor` head.
pub fn paginate(tagged: &[u8]) -> PagePlan {
    let mut lines: Vec<Bytes> = Vec::new();
    let mut secs: Vec<Bytes> = Vec::new();
    let mut block: Vec<bool> = Vec::new();
    let mut seclist: Vec<Bytes> = Vec::new();
    let mut secstart: HashMap<Bytes, usize> = HashMap::new();
    let mut secend: HashMap<Bytes, usize> = HashMap::new();
    for raw in tagged.split(|&c| c == b'\n') {
        if raw.is_empty() {
            continue;
        }
        if raw.starts_with(b"\x01repos\t") {
            continue;
        }
        let Some(t) = raw.iter().position(|&c| c == b'\t') else {
            continue;
        };
        let s = raw.get(..t).unwrap_or_default().to_vec();
        let text = raw.get(t + 1..).unwrap_or_default().to_vec();
        lines.push(text.clone());
        let total = lines.len();
        let first = !secstart.contains_key(&s);
        if first {
            seclist.push(s.clone());
            secstart.insert(s.clone(), total);
        }
        secend.insert(s.clone(), total);
        secs.push(s);
        block.push(
            first
                || text.starts_with(b"@entry ")
                || text.starts_with(b"@finding ")
                || text.starts_with(b"@task ")
                || text.starts_with(b"@anchor "),
        );
    }
    let total = lines.len();
    let mut pages: Vec<PageSpan> = Vec::new();
    if total > 0 {
        let mut cum = vec![0usize; total + 1];
        for j in 1..=total {
            cum[j] = cum[j - 1] + lines.get(j - 1).map_or(0, Vec::len) + 1;
        }
        let mut start = 1;
        while start <= total {
            let mut end = total;
            for j in start + 1..=total {
                if !block.get(j - 1).copied().unwrap_or(false) {
                    continue;
                }
                let pl = j - start;
                let pb =
                    cum.get(j - 1).copied().unwrap_or(0) - cum.get(start - 1).copied().unwrap_or(0);
                let mut k = j + 1;
                while k <= total && !block.get(k - 1).copied().unwrap_or(false) {
                    k += 1;
                }
                let bl = k - j;
                let bblk =
                    cum.get(k - 1).copied().unwrap_or(0) - cum.get(j - 1).copied().unwrap_or(0);
                if pl + bl > LINE_TARGET || pb + bblk > BYTE_BUDGET {
                    end = j - 1;
                    break;
                }
            }
            pages.push(PageSpan {
                first: start,
                last: end,
                section: secs.get(start - 1).cloned().unwrap_or_default(),
            });
            start = end + 1;
        }
    }
    let mut sections = Vec::new();
    for s in &seclist {
        let Some(&first) = secstart.get(s) else {
            continue;
        };
        let Some(&last) = secend.get(s) else {
            continue;
        };
        let from = page_of_pages(&pages, first);
        let to = page_of_pages(&pages, last);
        sections.push(SectionSpan {
            name: s.clone(),
            first,
            last,
            from,
            to,
        });
    }
    PagePlan {
        lines,
        sections,
        pages,
    }
}

/// The page a line lies on in a computed page list, 0 when none holds it.
fn page_of_pages(pages: &[PageSpan], line: usize) -> usize {
    pages
        .iter()
        .position(|p| line >= p.first && line <= p.last)
        .map_or(0, |i| i + 1)
}
