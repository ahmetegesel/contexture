//! The unit listing: session.list, session.active, and session.units decided from the storage's
//! answers and answered in the record's data protocol bytes. Every form asks the listing and the
//! parts today's record read, in today's order: the whole namespace's state keys, each unit's
//! state, then the journal of every candidate for the list, or each active unit's backlog for the
//! active form; the by-repo form reads the states alone. Nothing here reads a file, the clock, the
//! environment, or a stream, and nothing starts a program.

use crate::contract::{
    ident_valid, Answer, Bytes, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing,
    ListAnswer, Plan, ReadCall, ReadFailed, Refusal, RefusalKind, Unit, ERR_INVALID_ARGUMENT,
};
use crate::job::{ListForm, Units};
use crate::model::{jstr_list, last_event, state_json, str_list_json, Art, BlockKind, Kind, State};
use crate::text::{jbool, jstr, jstr_opt, q_join};
use crate::unit_records::{chain_display, fetch_listed, in_hand, parsed, InHand, ScopeRec};
use crate::wire::load_text as lt;

/// The derived next move's chain text: the innermost scope in hand's chain (joined when several
/// chains are in hand), else the first waiting scope's chain, else none. The one rule the unit
/// list and the load's `next:` line both read.
pub(crate) fn next_move_suffix(unit: &[u8], scopes: &[ScopeRec]) -> Option<Bytes> {
    if let Some((name, _)) = crate::unit_records::stored_scope_ring(scopes) {
        return Some(chain_display(unit, &name, scopes));
    }
    match in_hand(scopes) {
        InHand::None => scopes
            .iter()
            .find(|s| s.rec.value(b"status") == b"waiting")
            .map(|s| chain_display(unit, &s.name, scopes)),
        InHand::One(name) => Some(chain_display(unit, &name, scopes)),
        InHand::Several(names) => {
            let chains: Vec<Vec<u8>> = names
                .iter()
                .map(|n| chain_display(unit, n, scopes))
                .collect();
            Some(lt::joined(&chains))
        }
    }
}

/// The load's `next:` line over the derived next move: the ring line ending at a stored ring,
/// the chain text, or the no-work line.
pub(crate) fn next_line_text(unit: &[u8], scopes: &[ScopeRec]) -> Vec<u8> {
    if let Some((name, _)) = crate::unit_records::stored_scope_ring(scopes) {
        let chain = chain_display(unit, &name, scopes);
        return lt::next_ring(unit, &name, &chain);
    }
    match next_move_suffix(unit, scopes) {
        Some(chain) => lt::next_line(&chain),
        None => lt::next_none(),
    }
}

/// The listing's key of one unit part.
fn key(unit: &[u8], part: &[u8]) -> Key {
    Key::new(q_join(&[unit, b"/", part]))
}

/// The units the namespace's listing holds, in the listing's order: every key under the state
/// suffix, once, when its first segment is a unit name.
fn unit_names(keys: &[Bytes]) -> Vec<Bytes> {
    let mut units: Vec<Bytes> = Vec::new();
    for k in keys {
        let Some(u) = k.strip_suffix(b"/state") else {
            continue;
        };
        if u.contains(&b'/') || !ident_valid(u) {
            continue;
        }
        if !units.iter().any(|x| x.as_slice() == u) {
            units.push(u.to_vec());
        }
    }
    units
}

/// The namespace's listing: the one prefix ask today's whole-namespace read made.
fn listing(data: &Data, function: Function) -> Result<Vec<Bytes>, Decision> {
    let prefix = Key::new(Vec::new());
    match data.prefix(&prefix) {
        None => Err(Decision::Lacked(Lacked::Prefix { prefix })),
        Some(ListAnswer::Failed(f)) => Err(Decision::refused(Refusal::unreadable(
            function,
            ReadCall::List,
            f.clone(),
        ))),
        Some(ListAnswer::Keys(keys)) => Ok(unit_names(keys)),
    }
}

/// One key as today's single get: its value, absent, or the storage's failed read refused, never
/// read as absent.
fn one(
    data: &Data,
    key: Key,
    block: Option<BlockKind>,
    function: Function,
) -> Result<Option<Art>, Decision> {
    match data.group(std::slice::from_ref(&key)) {
        None => Err(Decision::Lacked(Lacked::Group { keys: vec![key] })),
        Some(GroupAnswer::Failed(f)) => Err(Decision::refused(Refusal::unreadable(
            function,
            ReadCall::Get,
            f.clone(),
        ))),
        Some(GroupAnswer::Keys(vals)) => Ok(vals
            .first()
            .and_then(|v| v.as_deref())
            .map(|v| Art::value(true, v, block))),
    }
}

/// One key as today's named-unit fetch read it: the group, and on a failed group the single get
/// once more, before the failure counts, as today's fallback did.
fn one_retry(
    data: &Data,
    key: Key,
    block: Option<BlockKind>,
    function: Function,
) -> Result<Option<Art>, Decision> {
    match one(data, key.clone(), block, function) {
        Err(Decision::Refused(r)) if matches!(r.kind, RefusalKind::ReadFailed { .. }) => {
            match data.group_at(std::slice::from_ref(&key), 1) {
                None => Err(Decision::Lacked(Lacked::Group { keys: vec![key] })),
                Some(GroupAnswer::Failed(f)) => Err(Decision::refused(Refusal::unreadable(
                    function,
                    ReadCall::Get,
                    f.clone(),
                ))),
                Some(GroupAnswer::Keys(vals)) => Ok(vals
                    .first()
                    .and_then(|v| v.as_deref())
                    .map(|v| Art::value(true, v, block))),
            }
        }
        other => other,
    }
}

/// A set of keys read in order, each a lone single-key group at its first occurrence, as today's
/// one-at-a-time reads read them: each answered key's bytes or its absence; the rest from the
/// first key not asked named at once as one lack; or the first failed read refused, never read as
/// absent.
fn read_set<'a>(
    data: &'a Data,
    keys: &[Key],
    function: Function,
) -> Result<Vec<Option<&'a [u8]>>, Decision> {
    let mut values = Vec::with_capacity(keys.len());
    for (i, key) in keys.iter().enumerate() {
        match data.group_at(std::slice::from_ref(key), 0) {
            None => {
                return Err(Decision::Lacked(Lacked::Groups {
                    groups: keys[i..].iter().map(|k| vec![k.clone()]).collect(),
                }))
            }
            Some(GroupAnswer::Failed(f)) => {
                return Err(Decision::refused(Refusal::unreadable(
                    function,
                    ReadCall::Get,
                    f.clone(),
                )))
            }
            Some(GroupAnswer::Keys(vals)) => values.push(vals.first().and_then(|v| v.as_deref())),
        }
    }
    Ok(values)
}

/// One present unit and the part its form reads beside the state.
struct Listed {
    unit: Bytes,
    state: Art,
    part: Art,
}

/// The fetched round: the units of the wire, and the list's journal arts by candidate unit.
struct Gathered {
    store: bool,
    units: Vec<Listed>,
    journals: Vec<(Bytes, Art)>,
}

fn absent() -> Art {
    Art::absent()
}

/// The repo's rule, as the record's by-repo form checked it before any read.
fn repo_ok(repo: &[u8]) -> bool {
    !repo.is_empty()
        && (repo[0].is_ascii_alphanumeric() || matches!(repo[0], b'.' | b'_' | b'-'))
        && repo
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'/' | b'-'))
}

/// The form's checks, before the first read, at today's order.
fn checked(job: &Units) -> Result<(), Decision> {
    match &job.form {
        ListForm::One(unit) => {
            if unit.is_empty() {
                return Err(Decision::refused(Refusal::new(
                    Function::SessionActive,
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::MissingUnit,
                )));
            }
            if Unit::new(unit).is_err() {
                return Err(Decision::refused(Refusal::new(
                    Function::SessionActive,
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::MalformedUnit { unit: unit.clone() },
                )));
            }
        }
        ListForm::Repo(repo) => {
            if repo.is_empty() {
                return Err(Decision::refused(Refusal::new(
                    Function::SessionUnits,
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::MissingRepo,
                )));
            }
            if !repo_ok(repo) {
                return Err(Decision::refused(Refusal::new(
                    Function::SessionUnits,
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::MalformedRepo { repo: repo.clone() },
                )));
            }
        }
        ListForm::List | ListForm::Active => {}
    }
    Ok(())
}

/// The form's fetched round, called from the top after each lack is answered.
fn gather(job: &Units, data: &Data, function: Function) -> Result<Gathered, Decision> {
    match &job.form {
        ListForm::List => {
            let candidates = listing(data, function)?;
            let state_keys: Vec<Key> = candidates.iter().map(|u| key(u, b"state")).collect();
            let states = read_set(data, &state_keys, function)?;
            let mut units = Vec::new();
            for (u, state) in candidates.iter().zip(states) {
                if let Some(v) = state {
                    units.push(Listed {
                        unit: u.clone(),
                        state: Art::value(true, v, None),
                        part: absent(),
                    });
                }
            }
            let journal_keys: Vec<Key> = candidates.iter().map(|u| key(u, b"journal")).collect();
            let journals_raw = read_set(data, &journal_keys, function)?;
            let mut journals = Vec::new();
            for (u, journal) in candidates.iter().zip(journals_raw) {
                let art =
                    journal.map_or_else(absent, |v| Art::value(true, v, Some(BlockKind::Journal)));
                journals.push((u.clone(), art));
            }
            Ok(Gathered {
                store: !units.is_empty(),
                units,
                journals,
            })
        }
        ListForm::Active => {
            let candidates = listing(data, function)?;
            let mut present: Vec<(Bytes, Art)> = Vec::new();
            for u in &candidates {
                if let Some(state) = one(data, key(u, b"state"), None, function)? {
                    present.push((u.clone(), state));
                }
            }
            let mut units = Vec::new();
            for (u, state) in present {
                let part = if State::from_art(&state).active() {
                    one(
                        data,
                        key(&u, b"backlog"),
                        Some(BlockKind::Backlog),
                        function,
                    )?
                    .unwrap_or_else(absent)
                } else {
                    absent()
                };
                units.push(Listed {
                    unit: u,
                    state,
                    part,
                });
            }
            Ok(Gathered {
                store: !units.is_empty(),
                units,
                journals: Vec::new(),
            })
        }
        ListForm::One(unit) => {
            let mut units = Vec::new();
            if let Some(state) = one_retry(data, key(unit, b"state"), None, function)? {
                let part = if State::from_art(&state).active() {
                    one(
                        data,
                        key(unit, b"backlog"),
                        Some(BlockKind::Backlog),
                        function,
                    )?
                    .unwrap_or_else(absent)
                } else {
                    absent()
                };
                units.push(Listed {
                    unit: unit.clone(),
                    state,
                    part,
                });
            }
            Ok(Gathered {
                store: !units.is_empty(),
                units,
                journals: Vec::new(),
            })
        }
        ListForm::Repo(_) => {
            let candidates = listing(data, function)?;
            let mut units = Vec::new();
            for u in &candidates {
                if let Some(state) = one(data, key(u, b"state"), None, function)? {
                    units.push(Listed {
                        unit: u.clone(),
                        state,
                        part: absent(),
                    });
                }
            }
            Ok(Gathered {
                store: !units.is_empty(),
                units,
                journals: Vec::new(),
            })
        }
    }
}

/// The whole listing's wire, its record-shaped count, or the read failure that stopped it: for a
/// verb that counts the ACTIVE units but answers the failure as data, as diagnose does.
pub(crate) enum ListingOutcome {
    Wire(Bytes),
    Count(u64),
    Failed(ReadFailed),
}

fn failed_outcome(r: Refusal) -> ListingOutcome {
    match r.kind {
        RefusalKind::ReadFailed { code, line, .. } => {
            ListingOutcome::Failed(ReadFailed { code, line })
        }
        _ => ListingOutcome::Failed(ReadFailed {
            code: 2,
            line: Vec::new(),
        }),
    }
}

/// One unit's record as the record-shaped listing reads it.
struct RecordUnit {
    unit: Bytes,
    status: Bytes,
    objective: Bytes,
    repos: Vec<Bytes>,
    next_move: Option<Bytes>,
}

/// The record-shaped round: the unit records and, where a form reads next moves, their scopes.
struct GatheredRecords {
    units: Vec<RecordUnit>,
}

fn record_store_word(present: bool) -> &'static [u8] {
    if present {
        b"\"present\""
    } else {
        b"\"absent\""
    }
}

/// The namespace listing's keys for a record-shaped drawer.
fn all_keys(data: &Data, function: Function) -> Result<Vec<Bytes>, Decision> {
    let prefix = Key::new(Vec::new());
    match data.prefix(&prefix) {
        None => Err(Decision::Lacked(Lacked::Prefix { prefix })),
        Some(ListAnswer::Failed(f)) => Err(Decision::refused(Refusal::unreadable(
            function,
            ReadCall::List,
            f.clone(),
        ))),
        Some(ListAnswer::Keys(keys)) => Ok(keys.clone()),
    }
}

/// The unit names of a record-shaped listing: the bare keys of the namespace, bytewise sorted.
fn record_unit_names(keys: &[Bytes]) -> Vec<Bytes> {
    let mut units: Vec<Bytes> = Vec::new();
    for k in keys {
        if k.contains(&b'/') || k.is_empty() || k.first() == Some(&b'_') || !ident_valid(k) {
            continue;
        }
        if !units.iter().any(|x| x.as_slice() == k.as_slice()) {
            units.push(k.clone());
        }
    }
    units.sort();
    units
}

/// The scope keys of one unit's scope prefix, in the listing's order, one segment past the prefix.
fn scope_keys_for(unit: &[u8], keys: &[Bytes]) -> Vec<Bytes> {
    let prefix = q_join(&[unit, b"/scope/"]);
    keys.iter()
        .filter(|k| {
            k.strip_prefix(prefix.as_slice())
                .is_some_and(|rest| !rest.is_empty() && !rest.contains(&b'/'))
        })
        .cloned()
        .collect()
}

/// The record-shaped fetched round, branch on the form: List reads every unit and every unit's
/// scopes (the --all listing carries each unit's next move); Active reads every unit's record and
/// only active units' scopes; One reads the named unit and its scopes when active; Repo reads
/// every unit's record for the known repos and the matching units' scopes.
fn gather_records(
    job: &Units,
    data: &Data,
    function: Function,
) -> Result<GatheredRecords, Decision> {
    let act: &[u8] = b"list";
    let keys = all_keys(data, function)?;
    let names = record_unit_names(&keys);
    let fetched = fetch_listed(data, &names, function, act)?;
    let mut units: Vec<RecordUnit> = Vec::new();
    for (key, bytes) in fetched {
        let rec = parsed(&bytes, function, act)?;
        units.push(RecordUnit {
            unit: key,
            status: rec.value(b"status"),
            objective: rec.value(b"objective"),
            repos: rec.values(b"repos"),
            next_move: None,
        });
    }
    let targets: Vec<Bytes> = match &job.form {
        ListForm::Active => units
            .iter()
            .filter(|u| u.status == b"active")
            .map(|u| u.unit.clone())
            .collect(),
        ListForm::List => units.iter().map(|u| u.unit.clone()).collect(),
        ListForm::One(unit) => units
            .iter()
            .filter(|u| &u.unit == unit && u.status == b"active")
            .map(|u| u.unit.clone())
            .collect(),
        ListForm::Repo(repo) => units
            .iter()
            .filter(|u| u.repos.iter().any(|r| r == repo))
            .map(|u| u.unit.clone())
            .collect(),
    };
    if !targets.is_empty() {
        let mut scope_keys: Vec<Bytes> = Vec::new();
        for t in &targets {
            scope_keys.extend(scope_keys_for(t, &keys));
        }
        let rows = fetch_listed(data, &scope_keys, function, act)?;
        let mut by_unit: Vec<(Bytes, Vec<ScopeRec>)> = Vec::new();
        for (key, bytes) in rows {
            let unit = key
                .split(|&c| c == b'/')
                .next()
                .unwrap_or_default()
                .to_vec();
            let name = key
                .rsplit(|&c| c == b'/')
                .next()
                .unwrap_or_default()
                .to_vec();
            let rec = parsed(&bytes, function, act)?;
            let scope = ScopeRec {
                name,
                key,
                bytes,
                rec,
            };
            if let Some((_, scopes)) = by_unit.iter_mut().find(|(u, _)| u == &unit) {
                scopes.push(scope);
            } else {
                by_unit.push((unit, vec![scope]));
            }
        }
        for u in units.iter_mut() {
            if let Some((_, scopes)) = by_unit.iter().find(|(name, _)| name == &u.unit) {
                u.next_move = next_move_suffix(&u.unit, scopes);
            }
        }
    }
    Ok(GatheredRecords { units })
}

fn record_unit_json(u: &RecordUnit) -> Bytes {
    q_join(&[
        b"{\"unit\":",
        &jstr(&u.unit),
        b",\"status\":",
        &jstr(&u.status),
        b",\"objective\":",
        &jstr(&u.objective),
        b",\"repos\":",
        &str_list_json(&u.repos),
        b",\"next_move\":",
        &jstr_opt(u.next_move.as_deref()),
        b"}",
    ])
}

fn record_units_array(units: &[&RecordUnit]) -> Bytes {
    let mut out = Vec::new();
    for (i, u) in units.iter().enumerate() {
        if i > 0 {
            out.push(b',');
        }
        out.extend_from_slice(&record_unit_json(u));
    }
    out
}

fn record_wire(form: &ListForm, g: &GatheredRecords) -> Bytes {
    let all = g.units.iter().collect::<Vec<_>>();
    match form {
        ListForm::List | ListForm::Active => q_join(&[
            b"{\"store\":",
            record_store_word(!g.units.is_empty()),
            b",\"record\":true,\"units\":[",
            &record_units_array(&all),
            b"]}",
        ]),
        ListForm::One(unit) => {
            let kept: Vec<&RecordUnit> = g.units.iter().filter(|u| &u.unit == unit).collect();
            q_join(&[
                b"{\"store\":",
                record_store_word(!kept.is_empty()),
                b",\"record\":true,\"units\":[",
                &record_units_array(&kept),
                b"]}",
            ])
        }
        ListForm::Repo(repo) => {
            let kept: Vec<&RecordUnit> = g
                .units
                .iter()
                .filter(|u| u.repos.iter().any(|r| r == repo))
                .collect();
            let mut known: Vec<Bytes> = Vec::new();
            for u in &g.units {
                for r in &u.repos {
                    if !known.contains(r) {
                        known.push(r.clone());
                    }
                }
            }
            known.sort();
            q_join(&[
                b"{\"repo\":",
                &jstr(repo),
                b",\"record\":true,\"store\":",
                record_store_word(!g.units.is_empty()),
                b",\"units\":[",
                &record_units_array(&kept),
                b"],\"known_repos\":[",
                &jstr_list(&known),
                b"]}",
            ])
        }
    }
}

/// The record-shaped active count for diagnose: the unit records' statuses alone, no scopes.
fn record_active_count(data: &Data, function: Function) -> Result<ListingOutcome, Decision> {
    let act: &[u8] = b"diagnose";
    let keys = match all_keys(data, function) {
        Ok(k) => k,
        Err(Decision::Refused(r)) => return Ok(failed_outcome(*r)),
        Err(d) => return Err(d),
    };
    let names = record_unit_names(&keys);
    let fetched = match fetch_listed(data, &names, function, act) {
        Ok(v) => v,
        Err(Decision::Refused(r)) => return Ok(failed_outcome(*r)),
        Err(d) => return Err(d),
    };
    let mut active: u64 = 0;
    for (_, bytes) in fetched {
        match parsed(&bytes, function, act) {
            Ok(rec) => {
                if rec.value(b"status") == b"active" {
                    active += 1;
                }
            }
            Err(Decision::Refused(r)) => return Ok(failed_outcome(*r)),
            Err(d) => return Err(d),
        }
    }
    Ok(ListingOutcome::Count(active))
}

/// The session.list wire over the fetched round, its failure carried as a value.
pub(crate) fn listed_wire(
    data: &Data,
    function: Function,
    record: bool,
) -> Result<ListingOutcome, Decision> {
    if record {
        return record_active_count(data, function);
    }
    let job = Units {
        caller: crate::job::Caller::default(),
        form: ListForm::List,
        record: false,
    };
    match gather(&job, data, function) {
        Ok(g) => Ok(ListingOutcome::Wire(list_wire(&g))),
        Err(Decision::Refused(r)) => Ok(failed_outcome(*r)),
        Err(d) => Err(d),
    }
}

/// The units and statuses of the active listing (all or one), in the wire's order: the same
/// asks session.active made, for a caller that narrows or widens its own scope.
pub(crate) fn active_units(
    form: ListForm,
    data: &Data,
    function: Function,
) -> Result<Vec<(Bytes, Bytes)>, Decision> {
    let job = Units {
        caller: crate::job::Caller::default(),
        form,
        record: false,
    };
    let g = gather(&job, data, function)?;
    Ok(g.units
        .iter()
        .map(|u| (u.unit.clone(), State::from_art(&u.state).status))
        .collect())
}

/// session.list, session.active, and session.units: a read job's plan after the fetched round.
pub fn decide_units(job: &Units, data: &Data) -> Decision {
    let function = job.form.function();
    if let Err(d) = checked(job) {
        return d;
    }
    let gathered = if job.record {
        gather_records(job, data, function).map(|_| ())
    } else {
        gather(job, data, function).map(|_| ())
    };
    match gathered {
        Ok(_) => Decision::Planned(Plan::read()),
        Err(d) => d,
    }
}

/// The listing's answer: the form's data protocol bytes over the fetched round.
pub fn answer_units(job: &Units, data: &Data, _plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    if job.record {
        let g = gather_records(job, data, job.form.function()).ok()?;
        return Some(Answer::Units {
            wire: record_wire(&job.form, &g),
        });
    }
    let g = gather(job, data, job.form.function()).ok()?;
    let wire = match &job.form {
        ListForm::List => list_wire(&g),
        ListForm::Active | ListForm::One(_) => active_wire(&g),
        ListForm::Repo(repo) => repo_wire(repo, &g),
    };
    Some(Answer::Units { wire })
}

/// The store word today's listing led with.
fn store_word(g: &Gathered) -> &'static [u8] {
    if g.store {
        b"\"present\""
    } else {
        b"\"absent\""
    }
}

/// session.list's wire: every unit's state with its journal's last event.
fn list_wire(g: &Gathered) -> Bytes {
    let mut o = q_join(&[b"{\"store\":", store_word(g), b",\"units\":["]);
    for (i, u) in g.units.iter().enumerate() {
        if i > 0 {
            o.push(b',');
        }
        let mut state = state_json(&u.unit, &State::from_art(&u.state));
        state.pop();
        o.extend_from_slice(&state);
        o.extend_from_slice(b",\"last_event\":");
        let journal = g
            .journals
            .iter()
            .find(|(name, _)| name == &u.unit)
            .map(|(_, a)| a);
        o.extend_from_slice(&jstr_opt(journal.and_then(last_event).as_deref()));
        o.push(b'}');
    }
    o.extend_from_slice(b"]}");
    o
}

/// session.active's wire: every unit's state and, when active, its derived next move.
fn active_wire(g: &Gathered) -> Bytes {
    let mut o = q_join(&[b"{\"store\":", store_word(g), b",\"units\":["]);
    for (i, u) in g.units.iter().enumerate() {
        if i > 0 {
            o.push(b',');
        }
        o.extend_from_slice(&active_listing(&u.unit, &u.state, &u.part));
    }
    o.extend_from_slice(b"]}");
    o
}

/// One unit's active listing, as today's active_listing wrote it.
fn active_listing(unit: &[u8], state: &Art, backlog: &Art) -> Bytes {
    let st = State::from_art(state);
    let mut j = state_json(unit, &st);
    j.pop();
    if !st.active() {
        j.extend_from_slice(b",\"next_task\":null,\"task_count\":null,\"backlog_present\":null}");
        return j;
    }
    let mut next: Option<(Bytes, Bytes)> = None;
    for it in &backlog.items {
        if it.kind() == Kind::Task && it.status() == b"IN_PROGRESS" {
            next = Some((it.slug().to_vec(), it.status().to_vec()));
            break;
        }
    }
    if next.is_none() {
        for it in &backlog.items {
            if it.kind() == Kind::Task && it.status() != b"DONE" {
                next = Some((it.slug().to_vec(), it.status().to_vec()));
                break;
            }
        }
    }
    let count = backlog
        .items
        .iter()
        .filter(|it| it.kind() == Kind::Task)
        .count();
    j.extend_from_slice(b",\"next_task\":");
    match next {
        Some((slug, status)) => j.extend_from_slice(&q_join(&[
            b"{\"slug\":",
            &jstr(&slug),
            b",\"status\":",
            &jstr(&status),
            b"}",
        ])),
        None => j.extend_from_slice(b"null"),
    }
    j.extend_from_slice(&q_join(&[
        b",\"task_count\":",
        count.to_string().as_bytes(),
        b",\"backlog_present\":",
        jbool(backlog.preamble.is_some()),
    ]));
    j.push(b'}');
    j
}

/// session.units' wire: the units whose repos name the repo, and every repo the units know.
fn repo_wire(repo: &[u8], g: &Gathered) -> Bytes {
    let mut units: Vec<Bytes> = Vec::new();
    let mut known: Vec<Bytes> = Vec::new();
    for u in &g.units {
        let st = State::from_art(&u.state);
        let mut hit = false;
        for r in &st.repos {
            if r.as_slice() == repo {
                hit = true;
            }
            if !known.contains(r) {
                known.push(r.clone());
            }
        }
        if hit {
            units.push(state_json(&u.unit, &st));
        }
    }
    known.sort();
    let mut out = Vec::new();
    for (i, s) in units.iter().enumerate() {
        if i > 0 {
            out.push(b',');
        }
        out.extend_from_slice(s);
    }
    q_join(&[
        b"{\"repo\":",
        &jstr(repo),
        b",\"units\":[",
        &out,
        b"],\"known_repos\":[",
        &jstr_list(&known),
        b"]}",
    ])
}
