//! Family one: the unit's begin, close, reopen, and update. Decisions are pure functions of the
//! job and the data handed in; answers read the plan's landed bytes and the data the decision
//! asked for.

use crate::contract::{
    Answer, Data, Decision, Function, HookTell, Landing, Plan, Refusal, Unit, ERR_ENTITY_EXISTS,
    ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION,
};
use crate::job::RecordJob;
use crate::record_write::mechanical::Change;
use crate::record_write::plan::RecordPlan;
use crate::store_text::{Action, Record};
use crate::unit_records::stamp::{resolve_stamp, stamp_action, ResolvedStamp};
use crate::unit_records::update::{
    apply_text_form, granular_of, parse_update, UpdateForm, UpdateSpec,
};
use crate::unit_records::{
    builtin_refs, chain_display, check_address_ref, hook_unit_close, load_prefix, load_scopes,
    load_unit, max_generated, need_decl, need_prefix, need_value, plan_fields, plan_granular,
    record_answer, referrers, referrers_ensure, refuse_text, scope_address, scope_part_of_missing,
    status_of, unit_address, PlanBase,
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

/// The unit slug from an operand that is a slug or a `unit#<slug>` address.
fn unit_slug(op: &[u8]) -> Option<Vec<u8>> {
    let slug = op.strip_prefix(b"unit#").unwrap_or(op);
    if slug.contains(&b'/') {
        return None;
    }
    Unit::new(slug).ok().map(|_| slug.to_vec())
}

/// The master unit and scope named by a `unit#<master>/scope/<scope>` address.
fn parse_scope_ref(addr: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let rest = addr.strip_prefix(b"unit#")?;
    let at = rest.windows(7).position(|w| w == b"/scope/")?;
    let master = &rest[..at];
    let scope = &rest[at + 7..];
    if master.is_empty() || scope.is_empty() || scope.contains(&b'/') {
        return None;
    }
    Unit::new(master).ok()?;
    Some((master.to_vec(), scope.to_vec()))
}

fn gen_id(letter: u8, n: u64) -> Vec<u8> {
    let mut out = vec![letter];
    out.extend_from_slice(n.to_string().as_bytes());
    out
}

fn prefix_keys(data: &Data, prefix: &[u8]) -> Vec<Vec<u8>> {
    let k = crate::contract::Key::new(prefix.to_vec());
    match data.prefix(&k) {
        Some(crate::contract::ListAnswer::Keys(keys)) => keys.clone(),
        _ => Vec::new(),
    }
}

fn stamp_gate(
    job: &RecordJob,
    data: &Data,
    function: Function,
    act: &[u8],
) -> Result<Option<Vec<u8>>, Decision> {
    let Some(raw) = job.flag(b"rhythm") else {
        return Ok(None);
    };
    let Some(stamp) = crate::unit_records::stamp::parse_stamp_flag(raw) else {
        return Ok(None);
    };
    match data.rhythm_in_force(Some(&stamp.name)) {
        Some(Err(f)) => Err(Decision::refused(Refusal::unreadable(
            function,
            f.call,
            f.failed.clone(),
        ))),
        Some(Ok(crate::contract::RhythmInForce::Steps { steps, .. })) => {
            Ok(crate::unit_records::stamp::check_stamp_against(&stamp, steps, act).ok())
        }
        _ => Ok(None),
    }
}

// ---------------------------------------------------------------- begin

/// Decide `ctx unit begin`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_unit_begin(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordUnitBegin;
    let act: &[u8] = unit_text::ACT_BEGIN;
    let Some(unit_op) = job.operand(0) else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::bad_name(act, b"", b"unit"),
        );
    };
    let Some(unit) = unit_slug(unit_op) else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::bad_name(act, unit_op, b"unit"),
        );
    };
    let objective = match job.flag(b"objective").filter(|v| !v.is_empty()) {
        Some(v) => v.to_vec(),
        None => {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::begin_no_objective(),
            );
        }
    };
    let note_text = match job.flag(b"note") {
        Some(v) => {
            if v.is_empty() {
                return refuse_text(
                    function,
                    ERR_INVALID_ARGUMENT,
                    unit_text::begin_empty_note(),
                );
            }
            Some(v.to_vec())
        }
        None => None,
    };
    // The unit must not exist yet.
    match need_value(data, &unit, function) {
        Err(d) => return d,
        Ok(Some(_)) => {
            return refuse_text(function, ERR_ENTITY_EXISTS, unit_text::begin_exists(&unit));
        }
        Ok(None) => {}
    }
    let mut plans = Vec::new();
    let hooks: Vec<HookTell> = Vec::new();

    // Part of another unit's scope: the unit's part_of and the master's wait.
    let part_of_flag = job.flag(b"part-of");
    let mut part_of_addr: Option<Vec<u8>> = None;
    let mut master_scope: Option<(Vec<u8>, Vec<u8>)> = None;
    if let Some(addr) = part_of_flag {
        let Some((master, scope)) = parse_scope_ref(addr) else {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::begin_bad_part_of(addr),
            );
        };
        let canon = match check_address_ref(
            data,
            addr,
            function,
            act,
            b"--part-of",
            unit_text::NEXT_PART_OF_FLAG,
        ) {
            Ok(c) => c,
            Err(d) => return d,
        };
        part_of_addr = Some(canon);
        master_scope = Some((master, scope));
    }
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let unit_decl = match need_decl(data, b"unit", &[b"unit"], function, act) {
        Ok(d) => d,
        Err(d) => return d,
    };
    let now = job.now.as_slice();
    let today = job.today.as_slice();

    let mut unit_actions = vec![
        Action::Set(b"title".to_vec(), unit.clone()),
        Action::Set(b"objective".to_vec(), objective.clone()),
        Action::Set(b"status".to_vec(), b"active".to_vec()),
    ];
    if let Some(addr) = &part_of_addr {
        unit_actions.push(Action::Set(b"part_of".to_vec(), addr.clone()));
    }
    if let Some(ResolvedStamp { stamp: st, .. }) = &stamp {
        unit_actions.push(stamp_action(st));
    }
    // The bootstrap alias carries the old repos argument as a compatibility fill at birth.
    for repo in job.flag_values(b"repos") {
        if !repo.is_empty() {
            unit_actions.push(Action::Add(b"repos".to_vec(), repo.to_vec()));
        }
    }
    let base = PlanBase {
        function,
        module: b"unit",
        decl: &unit_decl,
        record_name: &unit,
        old: None,
        unit: &unit,
        scope: None,
        now,
        today,
        caller: &job.caller,
    };
    match plan_fields(data, &base, &unit_actions, Vec::new(), None, None, None) {
        Ok(p) => plans.push(p),
        Err(d) => return d,
    }

    // The handback wait in the master unit about that scope.
    if let Some((master, scope)) = &master_scope {
        let wait_decl = match need_decl(data, b"unit", &[b"unit", b"wait"], function, act) {
            Ok(d) => d,
            Err(d) => return d,
        };
        let prefix = {
            let mut p = master.clone();
            p.extend_from_slice(b"/wait/");
            p
        };
        let keys = match need_prefix(data, &prefix, function, act) {
            Ok(k) => k,
            Err(d) => return d,
        };
        let id = gen_id(b'w', max_generated(&keys, b'w'));
        let wait_key = {
            let mut k = master.clone();
            k.extend_from_slice(b"/wait/");
            k.extend_from_slice(&id);
            k
        };
        let scope_addr = scope_address(master, scope);
        let wait_actions = vec![
            Action::Set(b"on".to_vec(), b"unit".to_vec()),
            Action::Set(b"for".to_vec(), objective.clone()),
            Action::Add(b"about".to_vec(), scope_addr),
            Action::Set(b"status".to_vec(), b"open".to_vec()),
            Action::Set(b"child".to_vec(), unit_address(&unit)),
        ];
        let wb = PlanBase {
            function,
            module: b"unit",
            decl: &wait_decl,
            record_name: &wait_key,
            old: None,
            unit: master,
            scope: Some(&wait_key),
            now,
            today,
            caller: &job.caller,
        };
        match crate::unit_records::plan_fields_unwalked(data, &wb, &wait_actions, Vec::new()) {
            Ok(p) => plans.push(p),
            Err(d) => return d,
        }
    }

    // The optional first note, about no scope.
    if let Some(text) = &note_text {
        let note_decl = match need_decl(data, b"unit", &[b"unit", b"note"], function, act) {
            Ok(d) => d,
            Err(d) => return d,
        };
        let prefix = {
            let mut p = unit.clone();
            p.extend_from_slice(b"/note/");
            p
        };
        let keys = match need_prefix(data, &prefix, function, act) {
            Ok(k) => k,
            Err(d) => return d,
        };
        let id = gen_id(b'n', max_generated(&keys, b'n'));
        let note_key = {
            let mut k = unit.clone();
            k.extend_from_slice(b"/note/");
            k.extend_from_slice(&id);
            k
        };
        let note_actions = vec![
            Action::Set(b"text".to_vec(), text.clone()),
            Action::Set(b"said_by".to_vec(), b"human".to_vec()),
            Action::Set(b"status".to_vec(), b"in_front".to_vec()),
        ];
        let nb = PlanBase {
            function,
            module: b"unit",
            decl: &note_decl,
            record_name: &note_key,
            old: None,
            unit: &unit,
            scope: Some(&note_key),
            now,
            today,
            caller: &job.caller,
        };
        match plan_fields(data, &nb, &note_actions, Vec::new(), None, None, None) {
            Ok(p) => plans.push(p),
            Err(d) => return d,
        }
    }
    done(plans, hooks)
}

/// Answer `ctx unit begin` after its landing.
pub fn answer_unit_begin(
    job: &RecordJob,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let function = Function::RecordUnitBegin;
    let act: &[u8] = unit_text::ACT_BEGIN;
    let unit = unit_slug(job.operand(0)?)?;
    let objective = job.flag(b"objective")?;
    let gate = stamp_gate(job, data, Function::RecordUnitBegin, act).ok()?;
    let mut part_line: Option<(Vec<u8>, Vec<u8>, Vec<u8>)> = None;
    if let Some(addr) = job.flag(b"part-of") {
        let (master, _scope) = parse_scope_ref(addr)?;
        let prefix = {
            let mut p = master.clone();
            p.extend_from_slice(b"/wait/");
            p
        };
        let keys = prefix_keys(data, &prefix);
        let id = gen_id(b'w', max_generated(&keys, b'w'));
        part_line = Some((addr.to_vec(), master, id));
    }
    let note = job.flag(b"note").map(|_| {
        let prefix = {
            let mut p = unit.clone();
            p.extend_from_slice(b"/note/");
            p
        };
        let keys = prefix_keys(data, &prefix);
        gen_id(b'n', max_generated(&keys, b'n'))
    });
    let part_ref = part_line
        .as_ref()
        .map(|(a, m, w)| (a.as_slice(), m.as_slice(), w.as_slice()));
    let out =
        unit_text::unit_begin_answer(&unit, objective, part_ref, note.as_deref(), gate.as_deref());
    let _ = function;
    Some(record_answer(Function::RecordUnitBegin, out, Vec::new()))
}

// ---------------------------------------------------------------- close

/// Decide `ctx unit close`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_unit_close(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordUnitClose;
    let act: &[u8] = unit_text::ACT_CLOSE;
    let Some(unit_op) = job.operand(0) else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::bad_name(act, b"", b"unit"),
        );
    };
    let Some(unit) = unit_slug(unit_op) else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::bad_name(act, unit_op, b"unit"),
        );
    };
    let unit_rec = match load_unit(data, &unit, function, act) {
        Ok(Some(u)) => u,
        Ok(None) => {
            return refuse_text(
                function,
                ERR_ENTITY_NOT_FOUND,
                unit_text::unit_missing(act, &unit),
            );
        }
        Err(d) => return d,
    };
    let scopes = match load_scopes(data, &unit, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let wait_prefix = {
        let mut p = unit.clone();
        p.extend_from_slice(b"/wait/");
        p
    };
    let waits = match load_prefix(data, &wait_prefix, function, act) {
        Ok(w) => w,
        Err(d) => return d,
    };
    let finding_prefix = {
        let mut p = unit.clone();
        p.extend_from_slice(b"/finding/");
        p
    };
    if let Err(d) = load_prefix(data, &finding_prefix, function, act) {
        return d;
    }
    let outcome = match job.flag(b"outcome").filter(|v| !v.is_empty()) {
        Some(v) => v.to_vec(),
        None => {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::close_no_outcome(&unit),
            );
        }
    };
    if status_of(&unit_rec.rec) == b"closed" {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::close_already(&unit),
        );
    }
    let open_scopes: Vec<Vec<u8>> = scopes
        .iter()
        .filter(|s| matches!(status_of(&s.rec).as_slice(), b"waiting" | b"in_hand"))
        .map(|s| s.name.clone())
        .collect();
    if !open_scopes.is_empty() {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::close_open_scopes(&unit, &open_scopes),
        );
    }
    let open_waits: Vec<Vec<u8>> = waits
        .iter()
        .filter(|(_, _, r)| r.value(b"status") == b"open" && r.values(b"about").is_empty())
        .map(|(k, _, _)| k.rsplit(|&c| c == b'/').next().unwrap_or(k).to_vec())
        .collect();
    if !open_waits.is_empty() {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::close_open_waits(&unit, &open_waits),
        );
    }
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let unit_decl = match need_decl(data, b"unit", &[b"unit"], function, act) {
        Ok(d) => d,
        Err(d) => return d,
    };
    let now = job.now.as_slice();
    let today = job.today.as_slice();
    let mut plans = Vec::new();
    let mut unit_actions = vec![
        Action::Set(b"status".to_vec(), b"closed".to_vec()),
        Action::Set(b"outcome".to_vec(), outcome.clone()),
    ];
    if let Some(ResolvedStamp { stamp: st, .. }) = &stamp {
        unit_actions.push(stamp_action(st));
    }
    let old_refs = builtin_refs(&unit_rec.rec, &unit_decl);
    let ub = PlanBase {
        function,
        module: b"unit",
        decl: &unit_decl,
        record_name: &unit,
        old: Some(&unit_rec.bytes),
        unit: &unit,
        scope: None,
        now,
        today,
        caller: &job.caller,
    };
    match plan_fields(data, &ub, &unit_actions, old_refs, None, None, None) {
        Ok(p) => plans.push(p),
        Err(d) => return d,
    }
    // Handback: the master's open wait on this unit about the scope it is part of.
    let part_of = unit_rec.rec.value(b"part_of");
    if let Some((master, scope)) = parse_scope_ref(&part_of) {
        let master_waits_prefix = {
            let mut p = master.clone();
            p.extend_from_slice(b"/wait/");
            p
        };
        let master_waits = match load_prefix(data, &master_waits_prefix, function, act) {
            Ok(w) => w,
            Err(d) => return d,
        };
        let child = unit_address(&unit);
        let scope_addr = scope_address(&master, &scope);
        let found = master_waits.iter().find(|(_, _, r)| {
            r.value(b"status") == b"open"
                && r.value(b"child") == child
                && r.values(b"about").iter().any(|a| a == &scope_addr)
        });
        if let Some((key, bytes, _)) = found {
            let wait_decl = match need_decl(data, b"unit", &[b"unit", b"wait"], function, act) {
                Ok(d) => d,
                Err(d) => return d,
            };
            let wait_actions = vec![
                Action::Set(b"status".to_vec(), b"arrived".to_vec()),
                Action::Set(b"what".to_vec(), outcome.clone()),
                Action::Set(b"read_at".to_vec(), unit_address(&unit)),
            ];
            let wb = PlanBase {
                function,
                module: b"unit",
                decl: &wait_decl,
                record_name: key,
                old: Some(bytes),
                unit: &master,
                scope: Some(key),
                now,
                today,
                caller: &job.caller,
            };
            match plan_fields(data, &wb, &wait_actions, Vec::new(), None, None, None) {
                Ok(p) => plans.push(p),
                Err(d) => return d,
            }
        }
    }
    done(plans, vec![hook_unit_close(&unit)])
}

/// Answer `ctx unit close` after its landing.
pub fn answer_unit_close(
    job: &RecordJob,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let act: &[u8] = unit_text::ACT_CLOSE;
    let unit = unit_slug(job.operand(0)?)?;
    let outcome: &[u8] = job.flag(b"outcome").filter(|v| !v.is_empty())?;
    let gate = stamp_gate(job, data, Function::RecordUnitClose, act).ok()?;
    let prefix = {
        let mut p = unit.clone();
        p.extend_from_slice(b"/finding/");
        p
    };
    let keys = prefix_keys(data, &prefix);
    let mut findings: Vec<Vec<u8>> = keys
        .iter()
        .filter_map(|k| {
            let gk = crate::contract::Key::new(k.clone());
            let crate::contract::Fetched::Value(v) = data.value(&gk)? else {
                return None;
            };
            let rec = crate::store_text::parse(v).ok()?;
            if rec.value(b"status") == b"stands" {
                Some(k.rsplit(|&c| c == b'/').next().unwrap_or(k).to_vec())
            } else {
                None
            }
        })
        .collect();
    findings.sort();
    let mut handback: Option<(Vec<u8>, Vec<u8>, Vec<u8>)> = None;
    let unit_key = crate::contract::Key::new(unit.clone());
    if let Some(crate::contract::Fetched::Value(v)) = data.value(&unit_key) {
        if let Ok(rec) = crate::store_text::parse(v) {
            let part_of = rec.value(b"part_of");
            if let Some((master, scope)) = parse_scope_ref(&part_of) {
                let mprefix = {
                    let mut p = master.clone();
                    p.extend_from_slice(b"/wait/");
                    p
                };
                let keys = prefix_keys(data, &mprefix);
                let child = unit_address(&unit);
                let scope_addr = scope_address(&master, &scope);
                for k in keys {
                    let gk = crate::contract::Key::new(k.clone());
                    let Some(crate::contract::Fetched::Value(wv)) = data.value(&gk) else {
                        continue;
                    };
                    let Ok(wr) = crate::store_text::parse(wv) else {
                        continue;
                    };
                    if wr.value(b"status") == b"open"
                        && wr.value(b"child") == child
                        && wr.values(b"about").iter().any(|a| a == &scope_addr)
                    {
                        let id = k.rsplit(|&c| c == b'/').next().unwrap_or(&k).to_vec();
                        handback = Some((id, master.clone(), scope.clone()));
                        break;
                    }
                }
            }
        }
    }
    let gates: Vec<Vec<u8>> = job
        .flag_values(b"close-gate")
        .into_iter()
        .map(<[u8]>::to_vec)
        .collect();
    let out = unit_text::unit_close_answer(
        &unit,
        outcome,
        &findings,
        handback
            .as_ref()
            .map(|(w, m, s)| (w.as_slice(), m.as_slice(), s.as_slice())),
        &gates,
        gate.as_deref(),
    );
    Some(record_answer(Function::RecordUnitClose, out, Vec::new()))
}

// ---------------------------------------------------------------- reopen

/// Decide `ctx unit reopen`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_unit_reopen(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordUnitReopen;
    let act: &[u8] = unit_text::ACT_REOPEN;
    let Some(unit_op) = job.operand(0) else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::bad_name(act, b"", b"unit"),
        );
    };
    let Some(unit) = unit_slug(unit_op) else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::bad_name(act, unit_op, b"unit"),
        );
    };
    let unit_rec = match load_unit(data, &unit, function, act) {
        Ok(Some(u)) => u,
        Ok(None) => {
            return refuse_text(
                function,
                ERR_ENTITY_NOT_FOUND,
                unit_text::unit_missing(act, &unit),
            );
        }
        Err(d) => return d,
    };
    let changed = job.flag(b"changed");
    let wrong = job.flag(b"wrong");
    let (how, why) = match (changed, wrong) {
        (Some(c), None) if !c.is_empty() => (Change::Changed, c.to_vec()),
        (None, Some(w)) if !w.is_empty() => (Change::Wrong, w.to_vec()),
        (None, None) => (Change::NotSaid, Vec::new()),
        _ => return refuse_text(function, ERR_INVALID_ARGUMENT, unit_text::reopen_reason()),
    };
    if status_of(&unit_rec.rec) != b"closed" {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::reopen_not_closed(&unit),
        );
    }
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let unit_decl = match need_decl(data, b"unit", &[b"unit"], function, act) {
        Ok(d) => d,
        Err(d) => return d,
    };
    let now = job.now.as_slice();
    let today = job.today.as_slice();
    let mut actions = vec![Action::Set(b"status".to_vec(), b"active".to_vec())];
    if let Some(ResolvedStamp { stamp: st, .. }) = &stamp {
        actions.push(stamp_action(st));
    }
    let old_refs = builtin_refs(&unit_rec.rec, &unit_decl);
    let ub = PlanBase {
        function,
        module: b"unit",
        decl: &unit_decl,
        record_name: &unit,
        old: Some(&unit_rec.bytes),
        unit: &unit,
        scope: None,
        now,
        today,
        caller: &job.caller,
    };
    match plan_fields(data, &ub, &actions, old_refs, Some(how), Some(&why), None) {
        Ok(p) => done(vec![p], Vec::new()),
        Err(d) => d,
    }
}

/// Answer `ctx unit reopen` after its landing.
pub fn answer_unit_reopen(
    job: &RecordJob,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = unit_slug(job.operand(0)?)?;
    let gate = stamp_gate(job, data, Function::RecordUnitReopen, b"reopen").ok()?;
    let changed = job.flag(b"changed").filter(|v| !v.is_empty());
    let wrong = job.flag(b"wrong").filter(|v| !v.is_empty());
    let out = if changed.is_none() && wrong.is_none() {
        unit_text::unit_reopen_not_said_answer(&unit, gate.as_deref())
    } else {
        let (is_wrong, why) = match (changed, wrong) {
            (Some(c), None) => (false, c),
            (None, Some(w)) => (true, w),
            _ => return None,
        };
        unit_text::unit_reopen_answer(&unit, is_wrong, why, gate.as_deref())
    };
    Some(record_answer(Function::RecordUnitReopen, out, Vec::new()))
}

// ---------------------------------------------------------------- update

const UNIT_PARTS: [&[u8]; 6] = [
    b"objective",
    b"title",
    b"outcome",
    b"part_of",
    b"repos",
    b"ref_units",
];

fn split_list(raw: &[u8]) -> Vec<Vec<u8>> {
    raw.split(|&c| c == b',')
        .map(|s| s.trim_ascii().to_vec())
        .filter(|s| !s.is_empty())
        .collect()
}

fn line_or_none(rec: &Record, name: &[u8]) -> Vec<u8> {
    let v = rec.value(name);
    if v.is_empty() {
        b"none".to_vec()
    } else {
        v
    }
}

fn join_comma(values: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, v) in values.iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(b", ");
        }
        out.extend_from_slice(v);
    }
    out
}

fn list_display(values: &[Vec<u8>]) -> Vec<u8> {
    if values.is_empty() {
        b"none".to_vec()
    } else {
        join_comma(values)
    }
}

fn builtin_ref_values(rec: &Record) -> Vec<Vec<u8>> {
    rec.field(b"ref")
        .map(|f| f.values.clone())
        .unwrap_or_default()
}

fn unit_part_actions(
    data: &Data,
    spec: &UpdateSpec<'_>,
    unit: &[u8],
    unit_rec: &crate::unit_records::UnitRec,
    function: Function,
    act: &[u8],
) -> Result<(Vec<Action>, Vec<Vec<u8>>), Decision> {
    let part = spec.part;
    let rec = &unit_rec.rec;
    let address = unit_address(unit);
    let refs_unchanged = builtin_ref_values(rec);
    match part {
        b"objective" | b"title" | b"outcome" => {
            let old = rec.value(part);
            let mut of = b"unit ".to_vec();
            of.extend_from_slice(unit);
            let new = apply_text_form(&old, spec, function, act, &of, &address)?;
            Ok((vec![Action::Set(part.to_vec(), new)], refs_unchanged))
        }
        b"repos" => {
            let UpdateForm::Set(v) = spec.form else {
                return Err(refuse_text(
                    function,
                    ERR_INVALID_ARGUMENT,
                    unit_text::update_set_only(act, part),
                ));
            };
            let mut actions = vec![Action::Unset(b"repos".to_vec())];
            if v != b"none" {
                for item in split_list(v) {
                    actions.push(Action::Add(b"repos".to_vec(), item));
                }
            }
            Ok((actions, refs_unchanged))
        }
        b"part_of" => {
            let UpdateForm::Set(v) = spec.form else {
                return Err(refuse_text(
                    function,
                    ERR_INVALID_ARGUMENT,
                    unit_text::update_set_only(act, part),
                ));
            };
            if v == b"none" {
                return Ok((vec![Action::Unset(b"part_of".to_vec())], refs_unchanged));
            }
            let missing = || {
                refuse_text(
                    function,
                    ERR_ENTITY_NOT_FOUND,
                    scope_part_of_missing(act, v, unit),
                )
            };
            let scopes = load_scopes(data, unit, function, act)?;
            let resolved: Vec<u8> = if let Some((master, scope_name)) = parse_scope_ref(v) {
                if master == unit {
                    let chain = chain_display(unit, &scope_name, &scopes);
                    return Err(refuse_text(
                        function,
                        ERR_INVALID_ARGUMENT,
                        unit_text::update_part_of_ring(&chain),
                    ));
                }
                v.to_vec()
            } else {
                match scopes.iter().find(|s| s.name == v) {
                    Some(s) => {
                        let chain = chain_display(unit, &s.name, &scopes);
                        return Err(refuse_text(
                            function,
                            ERR_INVALID_ARGUMENT,
                            unit_text::update_part_of_ring(&chain),
                        ));
                    }
                    None => return Err(missing()),
                }
            };
            let stored = check_address_ref(
                data,
                &resolved,
                function,
                act,
                b"--set",
                unit_text::NEXT_SET_SCOPE,
            )?;
            Ok((
                vec![Action::Set(b"part_of".to_vec(), stored)],
                refs_unchanged,
            ))
        }
        b"ref_units" => {
            let UpdateForm::Set(v) = spec.form else {
                return Err(refuse_text(
                    function,
                    ERR_INVALID_ARGUMENT,
                    unit_text::update_set_only(act, part),
                ));
            };
            let mut full = Vec::new();
            if v != b"none" {
                for item in split_list(v) {
                    let one = if item.starts_with(b"unit#") {
                        item
                    } else {
                        let mut t = b"unit#".to_vec();
                        t.extend_from_slice(&item);
                        t
                    };
                    let slug = one.strip_prefix(b"unit#").unwrap_or(b"");
                    if slug.is_empty() || slug.contains(&b'/') || Unit::new(slug).is_err() {
                        return Err(refuse_text(
                            function,
                            ERR_ENTITY_NOT_FOUND,
                            unit_text::ref_unit_missing(act, &one),
                        ));
                    }
                    if slug == unit {
                        return Err(refuse_text(
                            function,
                            ERR_INVALID_ARGUMENT,
                            unit_text::update_ref_units_ring(unit),
                        ));
                    }
                    let canon = check_address_ref(
                        data,
                        &one,
                        function,
                        act,
                        b"--set",
                        unit_text::NEXT_SET_UNIT,
                    )?;
                    full.push(canon);
                }
            }
            let mut actions = vec![Action::Unset(b"ref_units".to_vec())];
            for item in &full {
                actions.push(Action::Add(b"ref_units".to_vec(), item.clone()));
            }
            Ok((actions, refs_unchanged))
        }
        _ => Err(refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::update_unknown_part(act, part),
        )),
    }
}

/// Decide `ctx unit update`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_unit_update(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordUnitUpdate;
    let act: &[u8] = unit_text::ACT_UPDATE;
    let Some(unit_op) = job.operand(0) else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::bad_name(act, b"", b"unit"),
        );
    };
    let Some(unit) = unit_slug(unit_op) else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::bad_name(act, unit_op, b"unit"),
        );
    };
    let unit_rec = match load_unit(data, &unit, function, act) {
        Ok(Some(u)) => u,
        Ok(None) => {
            return refuse_text(
                function,
                ERR_ENTITY_NOT_FOUND,
                unit_text::unit_missing(act, &unit),
            );
        }
        Err(d) => return d,
    };
    let parts: Vec<&[u8]> = UNIT_PARTS.to_vec();
    let spec = match parse_update(job, function, act, &parts) {
        Ok(s) => s,
        Err(d) => return d,
    };
    if status_of(&unit_rec.rec) == b"closed" && !spec.reason.wrong() {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::update_closed(act, &unit),
        );
    }
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let unit_decl = match need_decl(data, b"unit", &[b"unit"], function, act) {
        Ok(d) => d,
        Err(d) => return d,
    };
    if let Err(d) = referrers_ensure(data, function, act) {
        return d;
    }
    let now = job.now.as_slice();
    let today = job.today.as_slice();
    let (mut actions, refs) = match unit_part_actions(data, &spec, &unit, &unit_rec, function, act)
    {
        Ok(v) => v,
        Err(d) => return d,
    };
    if let Some(ResolvedStamp { stamp: st, .. }) = &stamp {
        actions.push(stamp_action(st));
    }
    let ub = PlanBase {
        function,
        module: b"unit",
        decl: &unit_decl,
        record_name: &unit,
        old: Some(&unit_rec.bytes),
        unit: &unit,
        scope: None,
        now,
        today,
        caller: &job.caller,
    };
    let plans = if matches!(spec.part, b"repos" | b"part_of" | b"ref_units") {
        match plan_fields(
            data,
            &ub,
            &actions,
            refs,
            Some(spec.reason.change()),
            Some(spec.reason.why()),
            Some(spec.part),
        ) {
            Ok(p) => vec![p],
            Err(d) => return d,
        }
    } else {
        match plan_granular(
            data,
            &ub,
            granular_of(spec.form, spec.part),
            Some(spec.reason.change()),
            Some(spec.reason.why()),
        ) {
            Ok(p) => vec![p],
            Err(d) => return d,
        }
    };
    done(plans, Vec::new())
}

/// Answer `ctx unit update` after its landing.
pub fn answer_unit_update(
    job: &RecordJob,
    data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let function = Function::RecordUnitUpdate;
    let act: &[u8] = unit_text::ACT_UPDATE;
    let unit = unit_slug(job.operand(0)?)?;
    let parts: Vec<&[u8]> = UNIT_PARTS.to_vec();
    let spec = parse_update(job, function, act, &parts).ok()?;
    let unit_key = crate::contract::Key::new(unit.clone());
    let old_bytes = match data.value(&unit_key) {
        Some(crate::contract::Fetched::Value(v)) => v.to_vec(),
        _ => return None,
    };
    let old_rec = crate::store_text::parse(&old_bytes).ok()?;
    let new_bytes = plan
        .put(&unit_key)
        .map(<[u8]>::to_vec)
        .unwrap_or_else(|| old_bytes.clone());
    let new_rec = crate::store_text::parse(&new_bytes).ok()?;
    let unchanged = plan.put(&unit_key).is_none();
    let (before, now) = if spec.part == b"repos" || spec.part == b"ref_units" {
        (
            list_display(&old_rec.values(spec.part)),
            list_display(&new_rec.values(spec.part)),
        )
    } else {
        (
            line_or_none(&old_rec, spec.part),
            line_or_none(&new_rec, spec.part),
        )
    };
    let refs = referrers(data, &unit_address(&unit));
    let gate = stamp_gate(job, data, Function::RecordUnitUpdate, act).ok()?;
    let out = if unchanged {
        unit_text::update_answer_unchanged(
            &unit_address(&unit),
            spec.part,
            &before,
            &now,
            &refs,
            false,
            gate.as_deref(),
        )
    } else if spec.reason.not_said() {
        unit_text::update_answer_not_said(
            &unit_address(&unit),
            spec.part,
            &before,
            &now,
            &refs,
            gate.as_deref(),
        )
    } else {
        unit_text::update_answer(
            &unit_address(&unit),
            spec.part,
            spec.reason.wrong(),
            spec.reason.why(),
            &before,
            &now,
            &refs,
            None,
            gate.as_deref(),
        )
    };
    Some(record_answer(function, out, Vec::new()))
}
