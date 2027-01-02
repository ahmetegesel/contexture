//! Family one: the scope's begin, turn-to, park, conclude, drop, reopen, and update. Pure
//! decisions over the job and the data handed in, with answers rebuilt from the plan and data.

use crate::contract::{
    Answer, Data, Decision, Function, HookTell, Landing, Plan, Refusal, Unit, ERR_ENTITY_EXISTS,
    ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION,
};
use crate::job::{Caller, JoinedKind, JoinedRecordJob, RecordJob};
use crate::record_write::mechanical::Change;
use crate::record_write::plan::RecordPlan;
use crate::store_text::{Action, Decl, Record};
use crate::unit_records::stamp::{resolve_stamp, stamp_unit_plan, ResolvedStamp};
use crate::unit_records::update::{
    apply_text_form, granular_of, parse_update, refs_value, UpdateForm, UpdateSpec,
};
use crate::unit_records::{
    builtin_refs, chain_display, check_address_ref, hook_scope_concluded, hook_scope_dropped,
    hook_scope_in_hand, hook_scope_reopened, in_hand, load_prefix, load_scopes, load_unit,
    need_decl, need_value, parse_plan, plan_fields, plan_granular, record_answer, referrers,
    referrers_ensure, refuse_text, scope_address, scope_part_of_missing, status_display, status_of,
    unit_address, InHand, PlanBase, ScopeRec, UnitRec,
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

/// The unit and scope records and declarations one scope decision reads.
pub(crate) struct Ctx {
    pub unit: Vec<u8>,
    pub unit_rec: Option<UnitRec>,
    pub scopes: Vec<ScopeRec>,
    pub unit_decl: Decl,
    pub scope_decl: Decl,
}

/// Read the unit, its scopes, and the unit and scope declarations.
pub(crate) fn load_ctx(
    data: &Data,
    unit: &[u8],
    function: Function,
    act: &[u8],
) -> Result<Ctx, Decision> {
    let unit_rec = load_unit(data, unit, function, act)?;
    let scopes = load_scopes(data, unit, function, act)?;
    let unit_decl = need_decl(data, b"unit", &[b"unit"], function, act)?;
    let scope_decl = need_decl(data, b"unit", &[b"unit", b"scope"], function, act)?;
    Ok(Ctx {
        unit: unit.to_vec(),
        unit_rec,
        scopes,
        unit_decl,
        scope_decl,
    })
}

pub(crate) fn is_closed(ctx: &Ctx) -> bool {
    ctx.unit_rec
        .as_ref()
        .is_some_and(|u| status_of(&u.rec) == b"closed")
}

fn closed_refusal(ctx: &Ctx, function: Function, unit: &[u8]) -> Option<Decision> {
    if is_closed(ctx) {
        Some(refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::closed_unit(unit),
        ))
    } else {
        None
    }
}

/// Fill the optional scope operand from the one innermost scope in hand.
pub(crate) fn fill_scope(
    act: &[u8],
    function: Function,
    next_none: &[u8],
    next_side: &[u8],
    operand: Option<&[u8]>,
    scopes: &[ScopeRec],
) -> Result<(Vec<u8>, bool), Decision> {
    if let Some(s) = operand {
        return Ok((s.to_vec(), false));
    }
    match in_hand(scopes) {
        InHand::None => Err(refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::no_scope_in_hand(act, next_none.to_vec()),
        )),
        InHand::One(name) => Ok((name, true)),
        InHand::Several(names) => Err(refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::side_by_side(act, &names, next_side.to_vec()),
        )),
    }
}

/// Plan the unit record's stamp update, when the act carries `--rhythm`.
pub(crate) fn stamp_plan(
    data: &Data,
    ctx: &Ctx,
    stamp: &Option<ResolvedStamp>,
    function: Function,
    now: &[u8],
    today: &[u8],
    caller: &Caller,
) -> Result<Option<RecordPlan>, Decision> {
    let Some(rs) = stamp else {
        return Ok(None);
    };
    let Some(unit_rec) = &ctx.unit_rec else {
        return Ok(None);
    };
    let old_refs = builtin_refs(&unit_rec.rec, &ctx.unit_decl);
    let base = PlanBase {
        function,
        module: b"unit",
        decl: &ctx.unit_decl,
        record_name: &ctx.unit,
        old: Some(&unit_rec.bytes),
        unit: &ctx.unit,
        scope: None,
        now,
        today,
        caller,
    };
    stamp_unit_plan(data, &base, old_refs, &rs.stamp).map(Some)
}

fn find_scope<'a>(scopes: &'a [ScopeRec], name: &[u8]) -> Option<&'a ScopeRec> {
    scopes.iter().find(|s| s.name == name)
}

/// The one scope in hand of a unit read from the pre-landing data an answer is handed: the scope
/// an omitted operand was filled from.
fn answer_in_hand(data: &Data, unit: &[u8]) -> Option<Vec<u8>> {
    let prefix = unit_prefix(unit, b"scope");
    for k in prefix_keys(data, &prefix) {
        let bytes = data_bytes(data, &k)?;
        let rec = crate::store_text::parse(&bytes).ok()?;
        if status_of(&rec) == b"in_hand" {
            return Some(k.rsplit(|&c| c == b'/').next().unwrap_or(&k).to_vec());
        }
    }
    None
}

pub(crate) fn stamp_gate(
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

fn data_bytes(data: &Data, key: &[u8]) -> Option<Vec<u8>> {
    let gk = crate::contract::Key::new(key.to_vec());
    match data.value(&gk) {
        Some(crate::contract::Fetched::Value(v)) => Some(v.to_vec()),
        _ => None,
    }
}

fn prefix_keys(data: &Data, prefix: &[u8]) -> Vec<Vec<u8>> {
    let k = crate::contract::Key::new(prefix.to_vec());
    match data.prefix(&k) {
        Some(crate::contract::ListAnswer::Keys(keys)) => keys.clone(),
        _ => Vec::new(),
    }
}

fn unit_prefix(unit: &[u8], part: &[u8]) -> Vec<u8> {
    let mut p = unit.to_vec();
    p.extend_from_slice(b"/");
    p.extend_from_slice(part);
    p.extend_from_slice(b"/");
    p
}

fn unit_slug(op: &[u8]) -> Option<Vec<u8>> {
    let slug = op.strip_prefix(b"unit#").unwrap_or(op);
    if slug.contains(&b'/') {
        return None;
    }
    Unit::new(slug).ok().map(|_| slug.to_vec())
}

fn scope_ok(name: &[u8]) -> bool {
    !name.is_empty() && !name.contains(&b'/') && Unit::new(name).is_ok()
}

/// Split the optional-scope acts' operands: a unit slug with an optional scope operand, or one
/// full scope address `unit#<unit>/scope/<scope>` in operand 0.
fn scope_operands(job: &RecordJob) -> Option<(Vec<u8>, Option<Vec<u8>>)> {
    let op0 = job.operand(0)?;
    if let Some(rest) = op0.strip_prefix(b"unit#") {
        if let Some(at) = rest.windows(7).position(|w| w == b"/scope/") {
            let unit = &rest[..at];
            let scope = &rest[at + 7..];
            if Unit::new(unit).is_ok() && scope_ok(scope) && job.operand(1).is_none() {
                return Some((unit.to_vec(), Some(scope.to_vec())));
            }
        }
    }
    Some((unit_slug(op0)?, job.operand(1).map(<[u8]>::to_vec)))
}

// ---------------------------------------------------------------- begin

/// Decide `ctx unit scope begin`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_scope_begin(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordScopeBegin;
    let act: &[u8] = unit_text::ACT_SCOPE_BEGIN;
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
    let Some(scope_op) = job.operand(1) else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::scope_begin_no_name(&unit),
        );
    };
    let scope = scope_op.to_vec();
    if !scope_ok(&scope) {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::bad_name(act, &scope, b"scope"),
        );
    }
    let objective = match job.flag(b"objective").filter(|v| !v.is_empty()) {
        Some(v) => v.to_vec(),
        None => {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::scope_begin_no_objective(),
            );
        }
    };
    let ctx = match load_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    let Some(unit_rec) = &ctx.unit_rec else {
        return refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            unit_text::unit_missing(act, &unit),
        );
    };
    let _ = unit_rec;
    let later = job.has_flag(b"later");
    let part_of_flag = job.flag(b"part-of");
    if later && !job.has_flag(b"part-of") {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::scope_begin_later_part_of(),
        );
    }
    if find_scope(&ctx.scopes, &scope).is_some() {
        return refuse_text(
            function,
            ERR_ENTITY_EXISTS,
            unit_text::scope_exists(&scope, &unit),
        );
    }
    if let Some(d) = closed_refusal(&ctx, function, &unit) {
        return d;
    }
    let mut plans = Vec::new();

    // Resolve part_of: the stored value, its display, the filled note, and any waiting parent turned.
    let mut parent_name: Option<Vec<u8>> = None;
    let part_of_val: Vec<u8>;
    if let Some(v) = part_of_flag {
        if v == b"this" {
            match in_hand(&ctx.scopes) {
                InHand::One(p) => {
                    parent_name = Some(p.clone());
                    part_of_val = scope_address(&unit, &p);
                }
                InHand::Several(names) => {
                    return refuse_text(
                        function,
                        ERR_INVALID_TRANSITION,
                        unit_text::side_by_side(
                            act,
                            &names,
                            unit_text::SCOPE_PART_OF_NEXT.to_vec(),
                        ),
                    );
                }
                InHand::None => {
                    return refuse_text(
                        function,
                        ERR_INVALID_TRANSITION,
                        unit_text::scope_begin_this_none(),
                    );
                }
            }
        } else if v == b"none" {
            part_of_val = b"none".to_vec();
        } else {
            let head = scope_address(&unit, b"");
            let Some(name) = v.strip_prefix(&head[..]) else {
                return refuse_text(
                    function,
                    ERR_ENTITY_NOT_FOUND,
                    unit_text::scope_begin_part_of_missing(v, &unit),
                );
            };
            if !scope_ok(name) || find_scope(&ctx.scopes, name).is_none() {
                return refuse_text(
                    function,
                    ERR_ENTITY_NOT_FOUND,
                    unit_text::scope_begin_part_of_missing(v, &unit),
                );
            }
            parent_name = Some(name.to_vec());
            part_of_val = scope_address(&unit, name);
        }
    } else if later {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::scope_begin_later_part_of(),
        );
    } else {
        match in_hand(&ctx.scopes) {
            InHand::One(p) => {
                parent_name = Some(p.clone());
                part_of_val = scope_address(&unit, &p);
            }
            InHand::Several(names) => {
                return refuse_text(
                    function,
                    ERR_INVALID_TRANSITION,
                    unit_text::side_by_side(act, &names, unit_text::SCOPE_PART_OF_NEXT.to_vec()),
                );
            }
            InHand::None => {
                part_of_val = unit_address(&unit);
            }
        }
    }
    let criteria = job
        .flag(b"criteria")
        .filter(|v| !v.is_empty())
        .map(<[u8]>::to_vec);
    let description = job
        .flag(b"description")
        .filter(|v| !v.is_empty())
        .map(<[u8]>::to_vec);
    let details = job
        .flag(b"details")
        .filter(|v| !v.is_empty())
        .map(<[u8]>::to_vec);
    let mut plan_lines: Vec<crate::unit_records::PlanLine> = Vec::new();
    for raw in job.flag_values(b"plan") {
        for line in raw.split(|&c| c == b'\n') {
            if line.is_empty() {
                return refuse_text(
                    function,
                    ERR_INVALID_ARGUMENT,
                    unit_text::scope_begin_empty_plan(),
                );
            }
            plan_lines.push(crate::unit_records::PlanLine {
                text: line.to_vec(),
                ticked: false,
            });
        }
    }
    let mut refs = Vec::new();
    for r in job.flag_values(b"ref") {
        let canon = match check_address_ref(data, r, function, act, b"--ref", unit_text::NEXT_REF) {
            Ok(c) => c,
            Err(d) => return d,
        };
        refs.push(canon);
    }
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let now = job.now.as_slice();
    let today = job.today.as_slice();
    let mut actions = vec![
        Action::Set(b"title".to_vec(), scope.clone()),
        Action::Set(b"objective".to_vec(), objective.clone()),
        Action::Set(
            b"status".to_vec(),
            if later {
                b"waiting".to_vec()
            } else {
                b"in_hand".to_vec()
            },
        ),
        Action::Set(b"part_of".to_vec(), part_of_val),
    ];
    if let Some(c) = &criteria {
        actions.push(Action::Set(b"criteria".to_vec(), c.clone()));
    }
    if let Some(d) = &description {
        actions.push(Action::Set(b"description".to_vec(), d.clone()));
    }
    if let Some(d) = &details {
        actions.push(Action::Set(b"details".to_vec(), d.clone()));
    }
    if !plan_lines.is_empty() {
        actions.push(Action::Block(
            b"plan".to_vec(),
            crate::unit_records::emit_plan(&plan_lines),
        ));
    }
    let scope_key = crate::unit_records::record_name(&[&unit, b"scope", &scope]);
    let sb = PlanBase {
        function,
        module: b"unit",
        decl: &ctx.scope_decl,
        record_name: &scope_key,
        old: None,
        unit: &unit,
        scope: Some(&scope_key),
        now,
        today,
        caller: &job.caller,
    };
    match plan_fields(data, &sb, &actions, refs, None, None, None) {
        Ok(p) => plans.push(p),
        Err(d) => return d,
    }
    // A parent scope waiting turns in hand when a part is begun in it.
    let turned_parent = parent_name
        .as_ref()
        .filter(|p| find_scope(&ctx.scopes, p).is_some_and(|s| status_of(&s.rec) == b"waiting"))
        .cloned();
    if let Some(parent) = &turned_parent {
        let Some(prec) = find_scope(&ctx.scopes, parent) else {
            return refuse_text(
                function,
                ERR_ENTITY_NOT_FOUND,
                unit_text::scope_missing(act, parent, &unit, true),
            );
        };
        let refs = builtin_refs(&prec.rec, &ctx.scope_decl);
        let pb = PlanBase {
            function,
            module: b"unit",
            decl: &ctx.scope_decl,
            record_name: &prec.key,
            old: Some(&prec.bytes),
            unit: &unit,
            scope: Some(&prec.key),
            now,
            today,
            caller: &job.caller,
        };
        let pactions = vec![Action::Set(b"status".to_vec(), b"in_hand".to_vec())];
        match plan_fields(data, &pb, &pactions, refs, None, None, None) {
            Ok(p) => plans.push(p),
            Err(d) => return d,
        }
    }
    match stamp_plan(data, &ctx, &stamp, function, now, today, &job.caller) {
        Ok(Some(p)) => plans.push(p),
        Ok(None) => {}
        Err(d) => return d,
    }
    let mut hooks = Vec::new();
    if !later {
        hooks.push(hook_scope_in_hand(&unit, &scope));
    }
    if let Some(parent) = &turned_parent {
        hooks.push(hook_scope_in_hand(&unit, parent));
    }
    done(plans, hooks)
}

/// Answer `ctx unit scope begin` after its landing.
pub fn answer_scope_begin(
    job: &RecordJob,
    data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = unit_slug(job.operand(0)?)?;
    let scope = job.operand(1)?.to_vec();
    let objective = job.flag(b"objective")?;
    let later = job.has_flag(b"later");
    let gate = stamp_gate(
        job,
        data,
        Function::RecordScopeBegin,
        unit_text::ACT_SCOPE_BEGIN,
    )
    .ok()?;
    let prefix = unit_prefix(&unit, b"scope");
    let keys = prefix_keys(data, &prefix);
    let mut scopes: Vec<ScopeRec> = Vec::new();
    for k in keys {
        let bytes = data_bytes(data, &k)?;
        let rec = crate::store_text::parse(&bytes).ok()?;
        let name = k.rsplit(|&c| c == b'/').next().unwrap_or(&k).to_vec();
        scopes.push(ScopeRec {
            name,
            key: k,
            bytes,
            rec,
        });
    }
    let scope_key = crate::unit_records::record_name(&[&unit, b"scope", &scope]);
    let new_bytes = plan
        .put(&crate::contract::Key::new(scope_key.clone()))
        .map(<[u8]>::to_vec)
        .or_else(|| data_bytes(data, &scope_key));
    let new_rec = new_bytes
        .as_deref()
        .and_then(|b| crate::store_text::parse(b).ok());
    let part_of_val = new_rec
        .as_ref()
        .map(|r| r.value(b"part_of"))
        .unwrap_or_default();
    let (part_display, filled): (Vec<u8>, Option<&[u8]>) = if part_of_val == unit_address(&unit) {
        (
            unit_text::chain_base_unit(),
            Some(unit_text::FILLED_NO_SCOPE),
        )
    } else if part_of_val == b"none" {
        (unit_text::chain_base_nothing(), None)
    } else if let Some(p) = crate::unit_records::parent_scope_of(&part_of_val) {
        if job.flag(b"part-of").is_none() {
            (p, Some(unit_text::FILLED_SCOPE_IN_HAND))
        } else {
            (p, None)
        }
    } else {
        (part_of_val.clone(), None)
    };
    let turned_parent: Option<Vec<u8>> = crate::unit_records::parent_scope_of(&part_of_val)
        .filter(|p| find_scope(&scopes, p).is_some_and(|s| status_of(&s.rec) == b"waiting"));
    let criteria = job.flag(b"criteria").filter(|v| !v.is_empty());
    let mut plan_count = 0usize;
    for raw in job.flag_values(b"plan") {
        for line in raw.split(|&c| c == b'\n') {
            if !line.is_empty() {
                plan_count += 1;
            }
        }
    }
    let chain = if later {
        None
    } else if let Some(parent) = crate::unit_records::parent_scope_of(&part_of_val) {
        if find_scope(&scopes, &parent).is_some() {
            let mut ch = chain_display(&unit, &parent, &scopes);
            ch.extend_from_slice(b" > ");
            ch.extend_from_slice(&scope);
            Some(ch)
        } else {
            Some({
                let mut ch = part_of_val.clone();
                ch.extend_from_slice(b" > ");
                ch.extend_from_slice(&scope);
                ch
            })
        }
    } else {
        let base = if part_of_val == unit_address(&unit) {
            unit_text::chain_base_unit()
        } else {
            unit_text::chain_base_nothing()
        };
        Some({
            let mut ch = base;
            ch.extend_from_slice(b" > ");
            ch.extend_from_slice(&scope);
            ch
        })
    };
    let out = unit_text::scope_begin_answer(
        &unit,
        &scope,
        objective,
        later,
        &part_display,
        if filled.is_some() { filled } else { None },
        turned_parent.as_deref(),
        criteria,
        plan_count,
        chain.as_deref(),
        gate.as_deref(),
    );
    Some(record_answer(Function::RecordScopeBegin, out, Vec::new()))
}

// ---------------------------------------------------------------- turn-to

/// Decide `ctx unit scope turn-to`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_scope_turn_to(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordScopeTurnTo;
    let act: &[u8] = unit_text::ACT_SCOPE_TURN_TO;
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
    let Some(scope) = job.operand(1).map(<[u8]>::to_vec) else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::scope_begin_no_name(&unit),
        );
    };
    let ctx = match load_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    let Some(rec) = find_scope(&ctx.scopes, &scope) else {
        return refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            unit_text::scope_missing(act, &scope, &unit, false),
        );
    };
    let status = status_of(&rec.rec);
    if status != b"waiting" {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::scope_turn_not_waiting(&unit, &scope, &status_display(&status)),
        );
    }
    if let Some(d) = closed_refusal(&ctx, function, &unit) {
        return d;
    }
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let now = job.now.as_slice();
    let today = job.today.as_slice();
    let refs = builtin_refs(&rec.rec, &ctx.scope_decl);
    let sb = PlanBase {
        function,
        module: b"unit",
        decl: &ctx.scope_decl,
        record_name: &rec.key,
        old: Some(&rec.bytes),
        unit: &unit,
        scope: Some(&rec.key),
        now,
        today,
        caller: &job.caller,
    };
    let actions = vec![Action::Set(b"status".to_vec(), b"in_hand".to_vec())];
    let mut plans = Vec::new();
    match plan_fields(data, &sb, &actions, refs, None, None, None) {
        Ok(p) => plans.push(p),
        Err(d) => return d,
    }
    match stamp_plan(data, &ctx, &stamp, function, now, today, &job.caller) {
        Ok(Some(p)) => plans.push(p),
        Ok(None) => {}
        Err(d) => return d,
    }
    done(plans, vec![hook_scope_in_hand(&unit, &scope)])
}

/// Answer `ctx unit scope turn-to` after its landing.
pub fn answer_scope_turn_to(
    job: &RecordJob,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = unit_slug(job.operand(0)?)?;
    let scope = job.operand(1)?.to_vec();
    let gate = stamp_gate(
        job,
        data,
        Function::RecordScopeTurnTo,
        unit_text::ACT_SCOPE_TURN_TO,
    )
    .ok()?;
    let prefix = unit_prefix(&unit, b"scope");
    let keys = prefix_keys(data, &prefix);
    let mut scopes: Vec<ScopeRec> = Vec::new();
    let mut objective = Vec::new();
    let mut others: Vec<Vec<u8>> = Vec::new();
    for k in keys {
        let bytes = data_bytes(data, &k)?;
        let rec = crate::store_text::parse(&bytes).ok()?;
        let name = k.rsplit(|&c| c == b'/').next().unwrap_or(&k).to_vec();
        if name == scope {
            objective = rec.value(b"objective");
        } else if rec.value(b"status") == b"in_hand" {
            others.push(name.clone());
        }
        scopes.push(ScopeRec {
            name,
            key: k,
            bytes,
            rec,
        });
    }
    others.sort();
    let chain = chain_display(&unit, &scope, &scopes);
    let out = unit_text::scope_turn_answer(&scope, &objective, &chain, &others, gate.as_deref());
    Some(record_answer(Function::RecordScopeTurnTo, out, Vec::new()))
}

// ---------------------------------------------------------------- park

/// Decide `ctx unit scope park`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_scope_park(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordScopePark;
    let act: &[u8] = unit_text::ACT_SCOPE_PARK;
    let Some((unit, scope_operand)) = scope_operands(job) else {
        let op = job.operand(0).unwrap_or(b"");
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::bad_name(act, op, b"unit"),
        );
    };
    let ctx = match load_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    let next_none = unit_text::park_next_none(&unit);
    let next_side = unit_text::park_next_side();
    let (scope, _filled) = match fill_scope(
        act,
        function,
        &next_none,
        &next_side,
        scope_operand.as_deref(),
        &ctx.scopes,
    ) {
        Ok(v) => v,
        Err(d) => return d,
    };
    let Some(rec) = find_scope(&ctx.scopes, &scope) else {
        return refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            unit_text::scope_missing(act, &scope, &unit, false),
        );
    };
    let status = status_of(&rec.rec);
    if status != b"in_hand" {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::scope_status(
                act,
                &scope,
                &status_display(&status),
                unit_text::PARK_ONLY_IN_HAND.to_vec(),
            ),
        );
    }
    if let Some(d) = closed_refusal(&ctx, function, &unit) {
        return d;
    }
    let note_prefix = unit_prefix(&unit, b"note");
    if let Err(d) = load_prefix(data, &note_prefix, function, act) {
        return d;
    }
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let now = job.now.as_slice();
    let today = job.today.as_slice();
    let refs = builtin_refs(&rec.rec, &ctx.scope_decl);
    let sb = PlanBase {
        function,
        module: b"unit",
        decl: &ctx.scope_decl,
        record_name: &rec.key,
        old: Some(&rec.bytes),
        unit: &unit,
        scope: Some(&rec.key),
        now,
        today,
        caller: &job.caller,
    };
    let actions = vec![Action::Set(b"status".to_vec(), b"waiting".to_vec())];
    let mut plans = Vec::new();
    match plan_fields(data, &sb, &actions, refs, None, None, None) {
        Ok(p) => plans.push(p),
        Err(d) => return d,
    }
    match stamp_plan(data, &ctx, &stamp, function, now, today, &job.caller) {
        Ok(Some(p)) => plans.push(p),
        Ok(None) => {}
        Err(d) => return d,
    }
    done(plans, Vec::new())
}

/// Answer `ctx unit scope park` after its landing.
pub fn answer_scope_park(
    job: &RecordJob,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let (unit, scope_op) = scope_operands(job)?;
    let scope = match scope_op {
        Some(s) => s,
        None => answer_in_hand(data, &unit)?,
    };
    let gate = stamp_gate(
        job,
        data,
        Function::RecordScopePark,
        unit_text::ACT_SCOPE_PARK,
    )
    .ok()?;
    let key = crate::unit_records::record_name(&[&unit, b"scope", &scope]);
    let bytes = data_bytes(data, &key)?;
    let rec = crate::store_text::parse(&bytes).ok()?;
    let note_prefix = unit_prefix(&unit, b"note");
    let mut notes: Vec<crate::unit_records::KeyedRecord> = Vec::new();
    for k in prefix_keys(data, &note_prefix) {
        let Some(nb) = data_bytes(data, &k) else {
            continue;
        };
        let Ok(nr) = crate::store_text::parse(&nb) else {
            continue;
        };
        notes.push((k, nb, nr));
    }
    let scope_rec = ScopeRec {
        name: scope.clone(),
        key,
        bytes,
        rec,
    };
    let count = crate::unit_records::load::scope_note_count(&unit, &scope_rec, &notes);
    let line = crate::unit_records::load::waiting_scope_text(&scope_rec.rec, count);
    let out = unit_text::scope_park_answer(&scope, &line, gate.as_deref());
    Some(record_answer(Function::RecordScopePark, out, Vec::new()))
}

// ---------------------------------------------------------------- conclude

/// Decide `ctx unit scope conclude`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_scope_conclude(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordScopeConclude;
    let act: &[u8] = unit_text::ACT_SCOPE_CONCLUDE;
    let Some((unit, scope_operand)) = scope_operands(job) else {
        let op = job.operand(0).unwrap_or(b"");
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::bad_name(act, op, b"unit"),
        );
    };
    let outcome = match job.flag(b"outcome").filter(|v| !v.is_empty()) {
        Some(v) => v.to_vec(),
        None => {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::conclude_no_outcome(),
            );
        }
    };
    let ctx = match load_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    let next_none = unit_text::conclude_fill_next(&unit);
    let next_side = next_none.clone();
    let (scope, _filled) = match fill_scope(
        act,
        function,
        &next_none,
        &next_side,
        scope_operand.as_deref(),
        &ctx.scopes,
    ) {
        Ok(v) => v,
        Err(d) => return d,
    };
    let Some(rec) = find_scope(&ctx.scopes, &scope) else {
        return refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            unit_text::scope_missing(act, &scope, &unit, true),
        );
    };
    let criteria = rec.rec.value(b"criteria");
    let mut met = job.flag(b"met").filter(|v| !v.is_empty());
    if !criteria.is_empty() && met.is_none() {
        if job.has_flag(crate::unit_records::ALIAS_NOT_SAID_FLAG) {
            met = Some(crate::unit_records::NOT_SAID);
        } else {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::conclude_criteria(),
            );
        }
    }
    let _ = met;
    let status = status_of(&rec.rec);
    if matches!(status.as_slice(), b"concluded" | b"dropped") {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::scope_status(
                act,
                &scope,
                &status_display(&status),
                unit_text::REOPEN_FIRST.to_vec(),
            ),
        );
    }
    if let Some(d) = closed_refusal(&ctx, function, &unit) {
        return d;
    }
    let wait_prefix = unit_prefix(&unit, b"wait");
    let waits = match load_prefix(data, &wait_prefix, function, act) {
        Ok(w) => w,
        Err(d) => return d,
    };
    let note_prefix = unit_prefix(&unit, b"note");
    if let Err(d) = load_prefix(data, &note_prefix, function, act) {
        return d;
    }
    let finding_prefix = unit_prefix(&unit, b"finding");
    if let Err(d) = load_prefix(data, &finding_prefix, function, act) {
        return d;
    }
    let scope_addr = scope_address(&unit, &scope);
    let open_waits: Vec<Vec<u8>> = waits
        .iter()
        .filter(|(_, _, r)| {
            r.value(b"status") == b"open" && r.values(b"about").iter().any(|a| a == &scope_addr)
        })
        .map(|(k, _, _)| k.rsplit(|&c| c == b'/').next().unwrap_or(k).to_vec())
        .collect();
    if let Some(id) = open_waits.first() {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::scope_open_wait(b"", &scope, id),
        );
    }
    let open_parts: Vec<Vec<u8>> = ctx
        .scopes
        .iter()
        .filter(|s| {
            s.rec.value(b"part_of") == scope_addr
                && matches!(status_of(&s.rec).as_slice(), b"waiting" | b"in_hand")
        })
        .map(|s| s.name.clone())
        .collect();
    if !open_parts.is_empty() {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::conclude_open_parts(&unit, &scope, &open_parts),
        );
    }
    let mut digest_addrs: Vec<Vec<u8>> = Vec::new();
    let digests = job.flag_values(b"digests");
    if !digests.is_empty() {
        if let Err(d) = need_decl(data, b"unit", &[b"unit", b"entry"], function, act) {
            return d;
        }
        let refuse_digest = |value: &[u8], entry_shape: bool| {
            refuse_text(
                function,
                ERR_ENTITY_NOT_FOUND,
                unit_text::flag_ref_missing(act, value, &unit, entry_shape),
            )
        };
        for d in digests {
            let parsed = if let Some(rest) = d.strip_prefix(b"unit#") {
                rest.iter().position(|&c| c == b'/').and_then(|slash| {
                    let (owner, tail) = (&rest[..slash], &rest[slash + 1..]);
                    if owner == unit.as_slice() {
                        tail.strip_prefix(b"entry/")
                    } else {
                        None
                    }
                })
            } else {
                None
            };
            let entry_slug = parsed.filter(|slug| !slug.is_empty() && !slug.contains(&b'/'));
            let Some(slug) = entry_slug else {
                return refuse_digest(d, false);
            };
            let key = crate::unit_records::record_name(&[&unit, b"entry", slug]);
            let bytes = match need_value(data, &key, function) {
                Ok(Some(b)) => b,
                Ok(None) => return refuse_digest(d, true),
                Err(d) => return d,
            };
            if crate::store_text::parse(&bytes).is_err() {
                return refuse_digest(d, true);
            }
            digest_addrs.push(d.to_vec());
        }
    }
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let now = job.now.as_slice();
    let today = job.today.as_slice();
    let mut plans = Vec::new();
    let refs = builtin_refs(&rec.rec, &ctx.scope_decl);
    let sb = PlanBase {
        function,
        module: b"unit",
        decl: &ctx.scope_decl,
        record_name: &rec.key,
        old: Some(&rec.bytes),
        unit: &unit,
        scope: Some(&rec.key),
        now,
        today,
        caller: &job.caller,
    };
    let actions = vec![
        Action::Set(b"status".to_vec(), b"concluded".to_vec()),
        Action::Set(b"outcome".to_vec(), outcome.clone()),
    ];
    match plan_fields(data, &sb, &actions, refs, None, None, None) {
        Ok(p) => plans.push(p),
        Err(d) => return d,
    }
    // Old entries named by --digests are marked digested by this outcome.
    if !digest_addrs.is_empty() {
        let entry_decl = match need_decl(data, b"unit", &[b"unit", b"entry"], function, act) {
            Ok(d) => d,
            Err(d) => return d,
        };
        let mut keys = Vec::new();
        for d in &digest_addrs {
            let Some(part) = d.strip_prefix(b"unit#") else {
                continue;
            };
            keys.push(part.to_vec());
        }
        let rows = match crate::unit_records::fetch_listed(data, &keys, function, act) {
            Ok(r) => r,
            Err(d) => return d,
        };
        let left = unit_text::digested_outcome(&scope);
        for (key, bytes) in rows {
            let r = match crate::store_text::parse(&bytes) {
                Ok(r) => r,
                Err(_) => continue,
            };
            let refs = builtin_refs(&r, &entry_decl);
            let eb = PlanBase {
                function,
                module: b"unit",
                decl: &entry_decl,
                record_name: &key,
                old: Some(&bytes),
                unit: &unit,
                scope: Some(&key),
                now,
                today,
                caller: &job.caller,
            };
            let eactions = vec![
                Action::Set(b"status".to_vec(), b"digested".to_vec()),
                Action::Set(b"left_why".to_vec(), left.clone()),
            ];
            match plan_fields(data, &eb, &eactions, refs, None, None, None) {
                Ok(p) => plans.push(p),
                Err(d) => return d,
            }
        }
    }
    match stamp_plan(data, &ctx, &stamp, function, now, today, &job.caller) {
        Ok(Some(p)) => plans.push(p),
        Ok(None) => {}
        Err(d) => return d,
    }
    let hooks = vec![hook_scope_concluded(&unit, &scope)];
    done(plans, hooks)
}

/// Answer `ctx unit scope conclude` after its landing.
pub fn answer_scope_conclude(
    job: &RecordJob,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let (unit, scope_op) = scope_operands(job)?;
    let filled = scope_op.is_none();
    let scope = if let Some(s) = scope_op.as_deref() {
        s.to_vec()
    } else {
        let prefix = unit_prefix(&unit, b"scope");
        let keys = prefix_keys(data, &prefix);
        let mut found = None;
        for k in keys {
            let bytes = data_bytes(data, &k)?;
            let rec = crate::store_text::parse(&bytes).ok()?;
            if rec.value(b"status") == b"in_hand" {
                found = Some(k.rsplit(|&c| c == b'/').next().unwrap_or(&k).to_vec());
            }
        }
        found?
    };
    let outcome = job.flag(b"outcome")?;
    let gate = stamp_gate(
        job,
        data,
        Function::RecordScopeConclude,
        unit_text::ACT_SCOPE_CONCLUDE,
    )
    .ok()?;
    let key = crate::unit_records::record_name(&[&unit, b"scope", &scope]);
    let bytes = data_bytes(data, &key)?;
    let rec = crate::store_text::parse(&bytes).ok()?;
    let scope_addr = scope_address(&unit, &scope);
    let scopes_now = crate::unit_records::scopes_from_data(data, &unit);
    let about_closed = |a: &Vec<u8>| -> bool {
        if a == &scope_addr {
            return true;
        }
        scopes_now.iter().any(|s| {
            scope_address(&unit, &s.name) == *a
                && matches!(status_of(&s.rec).as_slice(), b"concluded" | b"dropped")
        })
    };
    let note_prefix = unit_prefix(&unit, b"note");
    let mut notes: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for k in prefix_keys(data, &note_prefix) {
        let Some(nb) = data_bytes(data, &k) else {
            continue;
        };
        let Ok(r) = crate::store_text::parse(&nb) else {
            continue;
        };
        let about = r.values(b"about");
        if r.value(b"status") == b"in_front"
            && about.iter().any(|a| a == &scope_addr)
            && about.iter().all(about_closed)
        {
            let id = k.rsplit(|&c| c == b'/').next().unwrap_or(&k).to_vec();
            notes.push((id, r.value(b"text")));
        }
    }
    let finding_prefix = unit_prefix(&unit, b"finding");
    let mut findings: Vec<Vec<u8>> = Vec::new();
    for k in prefix_keys(data, &finding_prefix) {
        let Some(fb) = data_bytes(data, &k) else {
            continue;
        };
        let Ok(r) = crate::store_text::parse(&fb) else {
            continue;
        };
        if r.value(b"settled_in") == scope_addr && r.value(b"status") == b"stands" {
            findings.push(k.rsplit(|&c| c == b'/').next().unwrap_or(&k).to_vec());
        }
    }
    findings.sort();
    let lines = parse_plan(rec.field(b"plan").map(|f| &f.body[..]).unwrap_or_default()).ok()?;
    let unticked: Vec<Vec<u8>> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| !l.ticked)
        .map(|(i, l)| unit_text::unticked_line((i + 1) as u64, &l.text))
        .collect();
    let digests: Vec<Vec<u8>> = job
        .flag_values(b"digests")
        .into_iter()
        .map(<[u8]>::to_vec)
        .collect();
    let parent = crate::unit_records::parent_scope_of(&rec.value(b"part_of"));
    let met_display: Option<&[u8]> = job.flag(b"met").filter(|v| !v.is_empty()).or_else(|| {
        (job.has_flag(crate::unit_records::ALIAS_NOT_SAID_FLAG)
            && !rec.value(b"criteria").is_empty())
        .then_some(crate::unit_records::NOT_SAID)
    });
    let out = unit_text::scope_conclude_answer(
        &scope,
        filled,
        outcome,
        met_display,
        &notes,
        &findings,
        &unticked,
        &digests,
        parent.as_deref(),
        gate.as_deref(),
    );
    Some(record_answer(
        Function::RecordScopeConclude,
        out,
        Vec::new(),
    ))
}

// ---------------------------------------------------------------- drop

/// Decide `ctx unit scope drop`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_scope_drop(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordScopeDrop;
    let act: &[u8] = unit_text::ACT_SCOPE_DROP;
    let Some((unit, scope_operand)) = scope_operands(job) else {
        let op = job.operand(0).unwrap_or(b"");
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::bad_name(act, op, b"unit"),
        );
    };
    let why = match job.flag(b"why").filter(|v| !v.is_empty()) {
        Some(v) => v.to_vec(),
        None if job.has_flag(crate::unit_records::ALIAS_NOT_SAID_FLAG) => {
            crate::unit_records::NOT_SAID.to_vec()
        }
        None => {
            return refuse_text(function, ERR_INVALID_ARGUMENT, unit_text::drop_no_why());
        }
    };
    let ctx = match load_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    let next_none = unit_text::drop_fill_next(&unit);
    let next_side = next_none.clone();
    let (scope, _filled) = match fill_scope(
        act,
        function,
        &next_none,
        &next_side,
        scope_operand.as_deref(),
        &ctx.scopes,
    ) {
        Ok(v) => v,
        Err(d) => return d,
    };
    let Some(rec) = find_scope(&ctx.scopes, &scope) else {
        return refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            unit_text::scope_missing(act, &scope, &unit, true),
        );
    };
    if let Some(d) = closed_refusal(&ctx, function, &unit) {
        return d;
    }
    let wait_prefix = unit_prefix(&unit, b"wait");
    let waits = match load_prefix(data, &wait_prefix, function, act) {
        Ok(w) => w,
        Err(d) => return d,
    };
    let scope_addr = scope_address(&unit, &scope);
    let open_waits: Vec<Vec<u8>> = waits
        .iter()
        .filter(|(_, _, r)| {
            r.value(b"status") == b"open" && r.values(b"about").iter().any(|a| a == &scope_addr)
        })
        .map(|(k, _, _)| k.rsplit(|&c| c == b'/').next().unwrap_or(k).to_vec())
        .collect();
    if let Some(id) = open_waits.first() {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::drop_open_wait(&scope, id),
        );
    }
    let open_parts: Vec<Vec<u8>> = ctx
        .scopes
        .iter()
        .filter(|s| {
            s.rec.value(b"part_of") == scope_addr
                && matches!(status_of(&s.rec).as_slice(), b"waiting" | b"in_hand")
        })
        .map(|s| s.name.clone())
        .collect();
    if !open_parts.is_empty() {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::drop_open_parts(&scope, &open_parts),
        );
    }
    let status = status_of(&rec.rec);
    if matches!(status.as_slice(), b"concluded" | b"dropped") {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::scope_status(
                act,
                &scope,
                &status_display(&status),
                unit_text::NOTHING_TO_DROP.to_vec(),
            ),
        );
    }
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let now = job.now.as_slice();
    let today = job.today.as_slice();
    let refs = builtin_refs(&rec.rec, &ctx.scope_decl);
    let sb = PlanBase {
        function,
        module: b"unit",
        decl: &ctx.scope_decl,
        record_name: &rec.key,
        old: Some(&rec.bytes),
        unit: &unit,
        scope: Some(&rec.key),
        now,
        today,
        caller: &job.caller,
    };
    let actions = vec![
        Action::Set(b"status".to_vec(), b"dropped".to_vec()),
        Action::Set(b"dropped_why".to_vec(), why.clone()),
    ];
    let mut plans = Vec::new();
    match plan_fields(data, &sb, &actions, refs, None, Some(&why), None) {
        Ok(p) => plans.push(p),
        Err(d) => return d,
    }
    match stamp_plan(data, &ctx, &stamp, function, now, today, &job.caller) {
        Ok(Some(p)) => plans.push(p),
        Ok(None) => {}
        Err(d) => return d,
    }
    done(plans, vec![hook_scope_dropped(&unit, &scope)])
}

/// Answer `ctx unit scope drop` after its landing.
pub fn answer_scope_drop(
    job: &RecordJob,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let (unit, scope_op) = scope_operands(job)?;
    let filled = scope_op.is_none();
    let scope = match scope_op {
        Some(s) => s,
        None => answer_in_hand(data, &unit)?,
    };
    let why: &[u8] = match job.flag(b"why").filter(|v| !v.is_empty()) {
        Some(v) => v,
        None if job.has_flag(crate::unit_records::ALIAS_NOT_SAID_FLAG) => {
            crate::unit_records::NOT_SAID
        }
        None => return None,
    };
    let gate = stamp_gate(
        job,
        data,
        Function::RecordScopeDrop,
        unit_text::ACT_SCOPE_DROP,
    )
    .ok()?;
    let out = unit_text::scope_drop_answer(&scope, filled, why, gate.as_deref());
    Some(record_answer(Function::RecordScopeDrop, out, Vec::new()))
}

// ---------------------------------------------------------------- reopen

/// Decide `ctx unit scope reopen`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_scope_reopen(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordScopeReopen;
    let act: &[u8] = unit_text::ACT_SCOPE_REOPEN;
    let Some((unit, scope_operand)) = scope_operands(job) else {
        let op = job.operand(0).unwrap_or(b"");
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::bad_name(act, op, b"unit"),
        );
    };
    let changed = job.flag(b"changed");
    let wrong = job.flag(b"wrong");
    let alias = job.has_flag(crate::unit_records::ALIAS_NOT_SAID_FLAG);
    let (how, why) = match (changed, wrong) {
        (Some(c), None) if !c.is_empty() => (Change::Changed, c.to_vec()),
        (None, Some(w)) if !w.is_empty() => (Change::Wrong, w.to_vec()),
        (None, None) if alias => (Change::NotSaid, Vec::new()),
        _ => {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::scope_reopen_reason(),
            );
        }
    };
    let ctx = match load_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    let next_none = unit_text::reopen_fill_next(&unit);
    let next_side = next_none.clone();
    let (scope, _filled) = match fill_scope(
        act,
        function,
        &next_none,
        &next_side,
        scope_operand.as_deref(),
        &ctx.scopes,
    ) {
        Ok(v) => v,
        Err(d) => return d,
    };
    let Some(rec) = find_scope(&ctx.scopes, &scope) else {
        return refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            unit_text::scope_missing(act, &scope, &unit, true),
        );
    };
    if let Some(d) = closed_refusal(&ctx, function, &unit) {
        return d;
    }
    let status = status_of(&rec.rec);
    if matches!(status.as_slice(), b"waiting" | b"in_hand") {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::scope_status(
                act,
                &scope,
                &status_display(&status),
                unit_text::REOPEN_ONLY_CLOSED.to_vec(),
            ),
        );
    }
    let note_prefix = unit_prefix(&unit, b"note");
    if let Err(d) = load_prefix(data, &note_prefix, function, act) {
        return d;
    }
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let now = job.now.as_slice();
    let today = job.today.as_slice();
    let refs = builtin_refs(&rec.rec, &ctx.scope_decl);
    let sb = PlanBase {
        function,
        module: b"unit",
        decl: &ctx.scope_decl,
        record_name: &rec.key,
        old: Some(&rec.bytes),
        unit: &unit,
        scope: Some(&rec.key),
        now,
        today,
        caller: &job.caller,
    };
    let actions = vec![Action::Set(b"status".to_vec(), b"waiting".to_vec())];
    let mut plans = Vec::new();
    match plan_fields(data, &sb, &actions, refs, Some(how), Some(&why), None) {
        Ok(p) => plans.push(p),
        Err(d) => return d,
    }
    match stamp_plan(data, &ctx, &stamp, function, now, today, &job.caller) {
        Ok(Some(p)) => plans.push(p),
        Ok(None) => {}
        Err(d) => return d,
    }
    done(plans, vec![hook_scope_reopened(&unit, &scope)])
}

/// Answer `ctx unit scope reopen` after its landing.
pub fn answer_scope_reopen(
    job: &RecordJob,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let (unit, scope_op) = scope_operands(job)?;
    let filled = scope_op.is_none();
    let scope = if let Some(s) = scope_op.as_deref() {
        s.to_vec()
    } else {
        let prefix = unit_prefix(&unit, b"scope");
        let mut found = None;
        for k in prefix_keys(data, &prefix) {
            let bytes = data_bytes(data, &k)?;
            let rec = crate::store_text::parse(&bytes).ok()?;
            if rec.value(b"status") == b"in_hand" {
                found = Some(k.rsplit(|&c| c == b'/').next().unwrap_or(&k).to_vec());
            }
        }
        found?
    };
    let changed = job.flag(b"changed").filter(|v| !v.is_empty());
    let wrong = job.flag(b"wrong").filter(|v| !v.is_empty());
    let alias_not_said = job.has_flag(crate::unit_records::ALIAS_NOT_SAID_FLAG)
        && changed.is_none()
        && wrong.is_none();
    let gate = stamp_gate(
        job,
        data,
        Function::RecordScopeReopen,
        unit_text::ACT_SCOPE_REOPEN,
    )
    .ok()?;
    let key = crate::unit_records::record_name(&[&unit, b"scope", &scope]);
    let bytes = data_bytes(data, &key)?;
    let rec = crate::store_text::parse(&bytes).ok()?;
    let kept_outcome = !rec.value(b"outcome").is_empty();
    let scope_addr = scope_address(&unit, &scope);
    let note_prefix = unit_prefix(&unit, b"note");
    let mut notes = Vec::new();
    for k in prefix_keys(data, &note_prefix) {
        let Some(nb) = data_bytes(data, &k) else {
            continue;
        };
        let Ok(r) = crate::store_text::parse(&nb) else {
            continue;
        };
        if r.value(b"status") == b"in_front" && r.values(b"about").iter().any(|a| a == &scope_addr)
        {
            notes.push(k.rsplit(|&c| c == b'/').next().unwrap_or(&k).to_vec());
        }
    }
    let out = if alias_not_said {
        unit_text::scope_reopen_not_said_answer(
            &scope,
            filled,
            kept_outcome,
            &notes,
            gate.as_deref(),
        )
    } else {
        let (is_wrong, why) = match (changed, wrong) {
            (Some(c), None) => (false, c),
            (None, Some(w)) => (true, w),
            _ => return None,
        };
        unit_text::scope_reopen_answer(
            &scope,
            filled,
            is_wrong,
            why,
            kept_outcome,
            &notes,
            gate.as_deref(),
        )
    };
    Some(record_answer(Function::RecordScopeReopen, out, Vec::new()))
}

// ---------------------------------------------------------------- update

const SCOPE_PARTS: [&[u8]; 10] = [
    b"objective",
    b"criteria",
    b"description",
    b"details",
    b"plan",
    b"outcome",
    b"dropped_why",
    b"part_of",
    b"refs",
    b"title",
];

fn plan_line_number(raw: &[u8]) -> Option<usize> {
    let text = std::str::from_utf8(raw).ok()?;
    if text.is_empty() || !text.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let n = text.parse::<usize>().ok()?;
    (n >= 1).then_some(n)
}

/// The scope update's plan-line work: the new plan lines, the trace part label, and whether the
/// update took a line's tick back (the one update that turns a waiting scope).
struct PlanEdit {
    lines: Vec<crate::unit_records::PlanLine>,
    part_label: Vec<u8>,
    untick_turn: bool,
}

fn plan_edit(
    old_lines: &[crate::unit_records::PlanLine],
    spec: &UpdateSpec<'_>,
    function: Function,
    act: &[u8],
    scope: &[u8],
    unit: &[u8],
    address: &[u8],
) -> Result<PlanEdit, Decision> {
    let Some(line_raw) = spec.line else {
        return Err(refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::scope_update_line_required(),
        ));
    };
    let Some(n) = plan_line_number(line_raw) else {
        return Err(refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::scope_update_line_not_in(scope, line_raw, unit),
        ));
    };
    if n > old_lines.len() {
        return Err(refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::scope_update_line_not_in(scope, line_raw, unit),
        ));
    }
    let mut lines = old_lines.to_vec();
    let mut untick_turn = false;
    match spec.form {
        UpdateForm::Set(v) if v == b"ticked" || v == b"unticked" => {
            let want = v == b"ticked";
            let old = lines[n - 1].ticked;
            if old && !want {
                untick_turn = true;
            }
            lines[n - 1].ticked = want;
        }
        _ => {
            let new_text = apply_text_form(
                &old_lines[n - 1].text,
                spec,
                function,
                act,
                b"plan",
                address,
            )?;
            if new_text.contains(&b'\n') || new_text.contains(&b'\r') {
                let flag: &[u8] = match spec.form {
                    UpdateForm::Replace { .. } => b"with",
                    UpdateForm::Add(_) => b"add",
                    UpdateForm::Set(_) => b"set",
                };
                return Err(refuse_text(
                    function,
                    ERR_INVALID_ARGUMENT,
                    unit_text::lane_value_one_line(act, flag),
                ));
            }
            lines[n - 1].text = new_text;
        }
    }
    Ok(PlanEdit {
        lines,
        part_label: unit_text::plan_line_part(&[line_raw.to_vec()]),
        untick_turn,
    })
}

/// Decide `ctx unit scope update`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_scope_update(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordScopeUpdate;
    let act: &[u8] = unit_text::ACT_SCOPE_UPDATE;
    let Some((unit, scope_operand)) = scope_operands(job) else {
        let op = job.operand(0).unwrap_or(b"");
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::bad_name(act, op, b"unit"),
        );
    };
    let ctx = match load_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    let parts: Vec<&[u8]> = SCOPE_PARTS.to_vec();
    let spec = match parse_update(job, function, act, &parts) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let next_none = unit_text::update_fill_next(&unit);
    let next_side = next_none.clone();
    let (scope, _filled) = match fill_scope(
        act,
        function,
        &next_none,
        &next_side,
        scope_operand.as_deref(),
        &ctx.scopes,
    ) {
        Ok(v) => v,
        Err(d) => return d,
    };
    let Some(rec) = find_scope(&ctx.scopes, &scope) else {
        return refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            unit_text::scope_missing(act, &scope, &unit, true),
        );
    };
    let status = status_of(&rec.rec);
    if spec.part == b"outcome" && status != b"concluded" {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::outcome_needs_concluded(&unit, &scope),
        );
    }
    if spec.part == b"dropped_why" && status != b"dropped" {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::dropped_why_needs_dropped(&unit, &scope),
        );
    }
    if is_closed(&ctx) && !spec.reason.wrong() {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::update_closed(act, &unit),
        );
    }
    if let Err(d) = referrers_ensure(data, function, act) {
        return d;
    }
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let now = job.now.as_slice();
    let today = job.today.as_slice();
    let address = scope_address(&unit, &scope);
    let old_lines = match parse_plan(
        rec.rec
            .field(b"plan")
            .map(|f| &f.body[..])
            .unwrap_or_default(),
    ) {
        Ok(l) => l,
        Err(_) => {
            return refuse_text(
                function,
                crate::store_text::ERR_SCHEMA_VIOLATION,
                unit_text::record_malformed(act),
            );
        }
    };
    let mut plans = Vec::new();
    let mut hooks = Vec::new();
    match spec.part {
        b"plan" => {
            let edit = match plan_edit(&old_lines, &spec, function, act, &scope, &unit, &address) {
                Ok(e) => e,
                Err(d) => return d,
            };
            let turned = edit.untick_turn && status == b"waiting";
            let mut actions = vec![Action::Block(
                b"plan".to_vec(),
                crate::unit_records::emit_plan(&edit.lines),
            )];
            if turned {
                actions.push(Action::Set(b"status".to_vec(), b"in_hand".to_vec()));
                hooks.push(hook_scope_in_hand(&unit, &scope));
            }
            let refs = builtin_refs(&rec.rec, &ctx.scope_decl);
            let sb = PlanBase {
                function,
                module: b"unit",
                decl: &ctx.scope_decl,
                record_name: &rec.key,
                old: Some(&rec.bytes),
                unit: &unit,
                scope: Some(&rec.key),
                now,
                today,
                caller: &job.caller,
            };
            match plan_fields(
                data,
                &sb,
                &actions,
                refs,
                Some(spec.reason.change()),
                Some(spec.reason.why()),
                Some(&edit.part_label),
            ) {
                Ok(p) => plans.push(p),
                Err(d) => return d,
            }
        }
        b"part_of" => {
            let UpdateForm::Set(v) = spec.form else {
                return refuse_text(
                    function,
                    ERR_INVALID_ARGUMENT,
                    unit_text::update_set_only(act, spec.part),
                );
            };
            let value = if v == b"none" {
                b"none".to_vec()
            } else {
                match crate::unit_records::resolve_one_scope(&ctx, &unit, v) {
                    Some((name, addr)) => {
                        if let Some(chain) =
                            crate::unit_records::scope_parent_ring(&scope, &name, &ctx.scopes)
                        {
                            return refuse_text(
                                function,
                                ERR_INVALID_ARGUMENT,
                                unit_text::scope_update_part_of_ring(&chain),
                            );
                        }
                        addr
                    }
                    None => {
                        return refuse_text(
                            function,
                            ERR_ENTITY_NOT_FOUND,
                            scope_part_of_missing(act, v, &unit),
                        );
                    }
                }
            };
            let refs = builtin_refs(&rec.rec, &ctx.scope_decl);
            let sb = PlanBase {
                function,
                module: b"unit",
                decl: &ctx.scope_decl,
                record_name: &rec.key,
                old: Some(&rec.bytes),
                unit: &unit,
                scope: Some(&rec.key),
                now,
                today,
                caller: &job.caller,
            };
            let actions = vec![Action::Set(b"part_of".to_vec(), value)];
            match plan_fields(
                data,
                &sb,
                &actions,
                refs,
                Some(spec.reason.change()),
                Some(spec.reason.why()),
                Some(spec.part),
            ) {
                Ok(p) => plans.push(p),
                Err(d) => return d,
            }
        }
        b"refs" => {
            let old_refs = builtin_refs(&rec.rec, &ctx.scope_decl);
            let new_refs = match refs_value(
                &old_refs,
                &spec,
                data,
                function,
                act,
                unit_text::NEXT_SET_ADDRESS,
                &address,
            ) {
                Ok(r) => r,
                Err(d) => return d,
            };
            let sb = PlanBase {
                function,
                module: b"unit",
                decl: &ctx.scope_decl,
                record_name: &rec.key,
                old: Some(&rec.bytes),
                unit: &unit,
                scope: Some(&rec.key),
                now,
                today,
                caller: &job.caller,
            };
            match plan_fields(
                data,
                &sb,
                &[],
                new_refs,
                Some(spec.reason.change()),
                Some(spec.reason.why()),
                Some(spec.part),
            ) {
                Ok(p) => plans.push(p),
                Err(d) => return d,
            }
        }
        b"objective" | b"criteria" | b"description" | b"details" | b"outcome" | b"dropped_why"
        | b"title" => {
            let old = rec.rec.value(spec.part);
            if let Err(d) = apply_text_form(&old, &spec, function, act, &address, &address) {
                return d;
            }
            let sb = PlanBase {
                function,
                module: b"unit",
                decl: &ctx.scope_decl,
                record_name: &rec.key,
                old: Some(&rec.bytes),
                unit: &unit,
                scope: Some(&rec.key),
                now,
                today,
                caller: &job.caller,
            };
            match plan_granular(
                data,
                &sb,
                granular_of(spec.form, spec.part),
                Some(spec.reason.change()),
                Some(spec.reason.why()),
            ) {
                Ok(p) => plans.push(p),
                Err(d) => return d,
            }
        }
        _ => {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::update_unknown_part(act, spec.part),
            );
        }
    }
    match stamp_plan(data, &ctx, &stamp, function, now, today, &job.caller) {
        Ok(Some(p)) => plans.push(p),
        Ok(None) => {}
        Err(d) => return d,
    }
    let _ = &mut plans;
    done(plans, hooks)
}

// ---------------------------------------------------------------- joined scope command

fn joined_act_job(base: &RecordJob, flags: Vec<crate::job::RecordFlag>) -> RecordJob {
    let mut job = base.clone();
    job.flags = flags;
    job.stdin = Vec::new();
    job
}

fn join_text_part(part: &[u8]) -> bool {
    matches!(
        part,
        b"objective"
            | b"criteria"
            | b"description"
            | b"details"
            | b"title"
            | b"outcome"
            | b"dropped_why"
    )
}

pub(crate) fn join_choice(changes: &[(Change, Vec<u8>, Vec<u8>)]) -> (Change, Vec<u8>, Vec<u8>) {
    if let Some((_, why, part)) = changes.iter().find(|(c, _, _)| *c == Change::Wrong) {
        return (Change::Wrong, why.clone(), part.clone());
    }
    if let Some((_, why, part)) = changes.iter().find(|(c, _, _)| *c == Change::Changed) {
        return (Change::Changed, why.clone(), part.clone());
    }
    (Change::NotSaid, Vec::new(), Vec::new())
}

pub(crate) fn join_part_label(changes: &[(Change, Vec<u8>, Vec<u8>)]) -> Vec<u8> {
    let mut parts: Vec<Vec<u8>> = Vec::new();
    for (_, _, part) in changes {
        if !parts.iter().any(|p| p == part) {
            parts.push(part.clone());
        }
    }
    parts.join(&b","[..])
}

fn logical_value(rec: Option<&Record>, current: &[(Vec<u8>, Vec<u8>)], name: &[u8]) -> Vec<u8> {
    if let Some((_, v)) = current.iter().find(|(k, _)| k == name) {
        return v.clone();
    }
    rec.map(|r| r.value(name)).unwrap_or_default()
}

fn set_logical(current: &mut Vec<(Vec<u8>, Vec<u8>)>, name: &[u8], value: Vec<u8>) {
    if let Some((_, v)) = current.iter_mut().find(|(k, _)| k == name) {
        *v = value;
    } else {
        current.push((name.to_vec(), value));
    }
}

fn logical_refs(rec: Option<&Record>, current: &[(Vec<u8>, Vec<u8>)]) -> Vec<Vec<u8>> {
    if let Some((_, joined)) = current.iter().find(|(k, _)| k == b"__refs") {
        if joined.is_empty() {
            return Vec::new();
        }
        return joined.split(|&c| c == b',').map(|s| s.to_vec()).collect();
    }
    rec.and_then(|r| r.field(b"ref").map(|f| f.values.clone()))
        .unwrap_or_default()
}

fn set_logical_refs(current: &mut Vec<(Vec<u8>, Vec<u8>)>, refs: &[Vec<u8>]) {
    let joined = refs.join(&b","[..]);
    if let Some((_, v)) = current.iter_mut().find(|(k, _)| k == b"__refs") {
        *v = joined;
    } else {
        current.push((b"__refs".to_vec(), joined));
    }
}

fn display_refs(refs: &[Vec<u8>]) -> Vec<u8> {
    if refs.is_empty() {
        b"none".to_vec()
    } else {
        refs.join(&b", "[..])
    }
}

fn display_one(v: &[u8]) -> Vec<u8> {
    if v.is_empty() {
        b"none".to_vec()
    } else {
        v.to_vec()
    }
}

/// Decide a joined scope command: `task add` joining scope begin with description/details
/// updates, or `task update` joining several scope update parts. Every act is validated first
/// and all land as one record write, one version and one trace.
///
/// # Errors
///
/// Returns the first act's refusal, landing nothing.
pub fn decide_scope_join(j: &JoinedRecordJob, data: &Data) -> Decision {
    let base = &j.job;
    let Some(unit_op) = base.operand(0) else {
        return refuse_text(
            Function::RecordScopeUpdate,
            ERR_INVALID_ARGUMENT,
            unit_text::bad_name(unit_text::ACT_SCOPE_UPDATE, b"", b"unit"),
        );
    };
    let Some(unit) = unit_slug(unit_op) else {
        return refuse_text(
            Function::RecordScopeUpdate,
            ERR_INVALID_ARGUMENT,
            unit_text::bad_name(unit_text::ACT_SCOPE_UPDATE, unit_op, b"unit"),
        );
    };
    let Some(scope_op) = base.operand(1) else {
        return refuse_text(
            Function::RecordScopeUpdate,
            ERR_INVALID_ARGUMENT,
            unit_text::scope_begin_no_name(&unit),
        );
    };
    let scope = scope_op.to_vec();
    if !scope_ok(&scope) {
        return refuse_text(
            Function::RecordScopeUpdate,
            ERR_INVALID_ARGUMENT,
            unit_text::bad_name(unit_text::ACT_SCOPE_UPDATE, &scope, b"scope"),
        );
    }
    let Some(first) = j.acts.first() else {
        return refuse_text(
            Function::RecordScopeUpdate,
            ERR_INVALID_ARGUMENT,
            unit_text::update_no_part(unit_text::ACT_SCOPE_UPDATE),
        );
    };
    let begin_first = first.kind == JoinedKind::ScopeBegin;
    let (function, act) = if begin_first {
        (Function::RecordScopeBegin, unit_text::ACT_SCOPE_BEGIN)
    } else {
        (Function::RecordScopeUpdate, unit_text::ACT_SCOPE_UPDATE)
    };
    let ctx = match load_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    let now = base.now.as_slice();
    let today = base.today.as_slice();
    let address = scope_address(&unit, &scope);
    let mut plans: Vec<RecordPlan> = Vec::new();
    let mut hooks: Vec<HookTell> = Vec::new();

    if begin_first {
        let begin_job = joined_act_job(base, first.flags.clone());
        let begin_act: &[u8] = unit_text::ACT_SCOPE_BEGIN;
        let Some(objective) = begin_job.flag(b"objective").filter(|v| !v.is_empty()) else {
            return refuse_text(
                Function::RecordScopeBegin,
                ERR_INVALID_ARGUMENT,
                unit_text::scope_begin_no_objective(),
            );
        };
        if ctx.unit_rec.is_none() {
            return refuse_text(
                Function::RecordScopeBegin,
                ERR_ENTITY_NOT_FOUND,
                unit_text::unit_missing(begin_act, &unit),
            );
        }
        if find_scope(&ctx.scopes, &scope).is_some() {
            return refuse_text(
                Function::RecordScopeBegin,
                ERR_ENTITY_EXISTS,
                unit_text::scope_exists(&scope, &unit),
            );
        }
        if let Some(d) = closed_refusal(&ctx, Function::RecordScopeBegin, &unit) {
            return d;
        }
        let later = begin_job.has_flag(b"later");
        let part_of_flag = begin_job.flag(b"part-of");
        let mut parent_name: Option<Vec<u8>> = None;
        let part_of_val: Vec<u8>;
        if let Some(v) = part_of_flag {
            if v == b"this" {
                match in_hand(&ctx.scopes) {
                    InHand::One(p) => {
                        parent_name = Some(p.clone());
                        part_of_val = scope_address(&unit, &p);
                    }
                    InHand::Several(names) => {
                        return refuse_text(
                            Function::RecordScopeBegin,
                            ERR_INVALID_TRANSITION,
                            unit_text::side_by_side(
                                begin_act,
                                &names,
                                unit_text::SCOPE_PART_OF_NEXT.to_vec(),
                            ),
                        );
                    }
                    InHand::None => {
                        return refuse_text(
                            Function::RecordScopeBegin,
                            ERR_INVALID_TRANSITION,
                            unit_text::scope_begin_this_none(),
                        );
                    }
                }
            } else if v == b"none" {
                part_of_val = b"none".to_vec();
            } else {
                let head = scope_address(&unit, b"");
                let Some(name) = v.strip_prefix(&head[..]) else {
                    return refuse_text(
                        Function::RecordScopeBegin,
                        ERR_ENTITY_NOT_FOUND,
                        unit_text::scope_begin_part_of_missing(v, &unit),
                    );
                };
                if !scope_ok(name) || find_scope(&ctx.scopes, name).is_none() {
                    return refuse_text(
                        Function::RecordScopeBegin,
                        ERR_ENTITY_NOT_FOUND,
                        unit_text::scope_begin_part_of_missing(v, &unit),
                    );
                }
                parent_name = Some(name.to_vec());
                part_of_val = scope_address(&unit, name);
            }
        } else if later {
            return refuse_text(
                Function::RecordScopeBegin,
                ERR_INVALID_ARGUMENT,
                unit_text::scope_begin_later_part_of(),
            );
        } else {
            match in_hand(&ctx.scopes) {
                InHand::One(p) => {
                    parent_name = Some(p.clone());
                    part_of_val = scope_address(&unit, &p);
                }
                InHand::Several(names) => {
                    return refuse_text(
                        Function::RecordScopeBegin,
                        ERR_INVALID_TRANSITION,
                        unit_text::side_by_side(
                            begin_act,
                            &names,
                            unit_text::SCOPE_PART_OF_NEXT.to_vec(),
                        ),
                    );
                }
                InHand::None => {
                    part_of_val = unit_address(&unit);
                }
            }
        }
        let criteria = begin_job
            .flag(b"criteria")
            .filter(|v| !v.is_empty())
            .map(<[u8]>::to_vec);
        let mut refs: Vec<Vec<u8>> = Vec::new();
        for r in begin_job.flag_values(b"ref") {
            let canon = match check_address_ref(
                data,
                r,
                Function::RecordScopeBegin,
                begin_act,
                b"--ref",
                unit_text::NEXT_REF,
            ) {
                Ok(c) => c,
                Err(d) => return d,
            };
            refs.push(canon);
        }
        let mut actions = vec![
            Action::Set(b"title".to_vec(), scope.clone()),
            Action::Set(b"objective".to_vec(), objective.to_vec()),
            Action::Set(
                b"status".to_vec(),
                if later {
                    b"waiting".to_vec()
                } else {
                    b"in_hand".to_vec()
                },
            ),
            Action::Set(b"part_of".to_vec(), part_of_val.clone()),
        ];
        if let Some(c) = &criteria {
            actions.push(Action::Set(b"criteria".to_vec(), c.clone()));
        }
        // Joined update acts after the begin: validate and fold into the same create.
        for a in &j.acts[1..] {
            let aj = joined_act_job(base, a.flags.clone());
            let spec = match parse_update(
                &aj,
                Function::RecordScopeUpdate,
                unit_text::ACT_SCOPE_UPDATE,
                &SCOPE_PARTS,
            ) {
                Ok(s) => s,
                Err(d) => return d,
            };
            if join_text_part(spec.part) {
                let old = match spec.part {
                    b"objective" => objective.to_vec(),
                    b"criteria" => criteria.clone().unwrap_or_default(),
                    _ => Vec::new(),
                };
                let new_val = match apply_text_form(
                    &old,
                    &spec,
                    Function::RecordScopeUpdate,
                    unit_text::ACT_SCOPE_UPDATE,
                    &address,
                    &address,
                ) {
                    Ok(v) => v,
                    Err(d) => return d,
                };
                actions.push(Action::Set(spec.part.to_vec(), new_val));
            } else if spec.part == b"refs" {
                refs = match refs_value(
                    &refs,
                    &spec,
                    data,
                    Function::RecordScopeUpdate,
                    unit_text::ACT_SCOPE_UPDATE,
                    unit_text::NEXT_SET_ADDRESS,
                    &address,
                ) {
                    Ok(r) => r,
                    Err(d) => return d,
                };
            } else {
                return refuse_text(
                    Function::RecordScopeUpdate,
                    ERR_INVALID_ARGUMENT,
                    unit_text::update_unknown_part(unit_text::ACT_SCOPE_UPDATE, spec.part),
                );
            }
        }
        let stamp = match resolve_stamp(base, data, Function::RecordScopeBegin, begin_act) {
            Ok(s) => s,
            Err(d) => return d,
        };
        let scope_key = crate::unit_records::record_name(&[&unit, b"scope", &scope]);
        let sb = PlanBase {
            function: Function::RecordScopeBegin,
            module: b"unit",
            decl: &ctx.scope_decl,
            record_name: &scope_key,
            old: None,
            unit: &unit,
            scope: Some(&scope_key),
            now,
            today,
            caller: &base.caller,
        };
        match plan_fields(data, &sb, &actions, refs, None, None, None) {
            Ok(p) => plans.push(p),
            Err(d) => return d,
        }
        let turned_parent = parent_name
            .as_ref()
            .filter(|p| find_scope(&ctx.scopes, p).is_some_and(|s| status_of(&s.rec) == b"waiting"))
            .cloned();
        if let Some(parent) = &turned_parent {
            let Some(prec) = find_scope(&ctx.scopes, parent) else {
                return refuse_text(
                    Function::RecordScopeBegin,
                    ERR_ENTITY_NOT_FOUND,
                    unit_text::scope_missing(begin_act, parent, &unit, true),
                );
            };
            let prefs = builtin_refs(&prec.rec, &ctx.scope_decl);
            let pb = PlanBase {
                function: Function::RecordScopeBegin,
                module: b"unit",
                decl: &ctx.scope_decl,
                record_name: &prec.key,
                old: Some(&prec.bytes),
                unit: &unit,
                scope: Some(&prec.key),
                now,
                today,
                caller: &base.caller,
            };
            let pactions = vec![Action::Set(b"status".to_vec(), b"in_hand".to_vec())];
            match plan_fields(data, &pb, &pactions, prefs, None, None, None) {
                Ok(p) => plans.push(p),
                Err(d) => return d,
            }
        }
        match stamp_plan(
            data,
            &ctx,
            &stamp,
            Function::RecordScopeBegin,
            now,
            today,
            &base.caller,
        ) {
            Ok(Some(p)) => plans.push(p),
            Ok(None) => {}
            Err(d) => return d,
        }
        if !later {
            hooks.push(hook_scope_in_hand(&unit, &scope));
        }
        if let Some(parent) = &turned_parent {
            hooks.push(hook_scope_in_hand(&unit, parent));
        }
        return done(plans, hooks);
    }

    // The update-only joined command: one existing scope, one record write for all parts.
    let Some(rec) = find_scope(&ctx.scopes, &scope) else {
        return refuse_text(
            Function::RecordScopeUpdate,
            ERR_ENTITY_NOT_FOUND,
            unit_text::scope_missing(act, &scope, &unit, true),
        );
    };
    if let Err(d) = referrers_ensure(data, Function::RecordScopeUpdate, act) {
        return d;
    }
    let mut actions: Vec<Action> = Vec::new();
    let mut current: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let mut final_refs: Option<Vec<Vec<u8>>> = None;
    let mut changes: Vec<(Change, Vec<u8>, Vec<u8>)> = Vec::new();
    for a in &j.acts {
        let aj = joined_act_job(base, a.flags.clone());
        let spec = match parse_update(
            &aj,
            Function::RecordScopeUpdate,
            unit_text::ACT_SCOPE_UPDATE,
            &SCOPE_PARTS,
        ) {
            Ok(s) => s,
            Err(d) => return d,
        };
        if is_closed(&ctx) && !spec.reason.wrong() {
            return refuse_text(
                Function::RecordScopeUpdate,
                ERR_INVALID_TRANSITION,
                unit_text::update_closed(act, &unit),
            );
        }
        if join_text_part(spec.part) {
            let old = logical_value(Some(&rec.rec), &current, spec.part);
            let new_val = match apply_text_form(
                &old,
                &spec,
                Function::RecordScopeUpdate,
                unit_text::ACT_SCOPE_UPDATE,
                &address,
                &address,
            ) {
                Ok(v) => v,
                Err(d) => return d,
            };
            actions.push(Action::Set(spec.part.to_vec(), new_val.clone()));
            set_logical(&mut current, spec.part, new_val);
        } else if spec.part == b"refs" {
            let current = final_refs
                .clone()
                .unwrap_or_else(|| builtin_refs(&rec.rec, &ctx.scope_decl));
            let new_refs = match refs_value(
                &current,
                &spec,
                data,
                Function::RecordScopeUpdate,
                unit_text::ACT_SCOPE_UPDATE,
                unit_text::NEXT_SET_ADDRESS,
                &address,
            ) {
                Ok(r) => r,
                Err(d) => return d,
            };
            final_refs = Some(new_refs);
        } else {
            return refuse_text(
                Function::RecordScopeUpdate,
                ERR_INVALID_ARGUMENT,
                unit_text::update_unknown_part(unit_text::ACT_SCOPE_UPDATE, spec.part),
            );
        }
        changes.push((
            spec.reason.change(),
            spec.reason.why().to_vec(),
            spec.part.to_vec(),
        ));
    }
    let stamp = match resolve_stamp(base, data, Function::RecordScopeUpdate, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let (how, why, _) = join_choice(&changes);
    let part_label = join_part_label(&changes);
    let refs = final_refs.unwrap_or_else(|| builtin_refs(&rec.rec, &ctx.scope_decl));
    let sb = PlanBase {
        function: Function::RecordScopeUpdate,
        module: b"unit",
        decl: &ctx.scope_decl,
        record_name: &rec.key,
        old: Some(&rec.bytes),
        unit: &unit,
        scope: Some(&rec.key),
        now,
        today,
        caller: &base.caller,
    };
    match plan_fields(
        data,
        &sb,
        &actions,
        refs,
        Some(how),
        Some(why.as_slice()),
        Some(part_label.as_slice()),
    ) {
        Ok(p) => plans.push(p),
        Err(d) => return d,
    }
    match stamp_plan(
        data,
        &ctx,
        &stamp,
        Function::RecordScopeUpdate,
        now,
        today,
        &base.caller,
    ) {
        Ok(Some(p)) => plans.push(p),
        Ok(None) => {}
        Err(d) => return d,
    }
    done(plans, hooks)
}

/// Answer a joined scope command after its landing: each act's answer from the logical state
/// between acts, the joined tail line, and the next gate once when stamped.
pub fn answer_scope_join(
    j: &JoinedRecordJob,
    data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let base = &j.job;
    let unit = unit_slug(base.operand(0)?)?;
    let scope = base.operand(1)?.to_vec();
    let key = crate::unit_records::record_name(&[&unit, b"scope", &scope]);
    let old_bytes = data_bytes(data, &key);
    let new_bytes = plan
        .put(&crate::contract::Key::new(key.clone()))
        .map(<[u8]>::to_vec)
        .or_else(|| old_bytes.clone())?;
    let old_rec = old_bytes
        .as_deref()
        .and_then(|b| crate::store_text::parse(b).ok());
    let new_rec = crate::store_text::parse(&new_bytes).ok()?;
    let _ = &new_rec;
    let address = scope_address(&unit, &scope);
    let refs = referrers(data, &address);
    let mut out = Vec::new();
    let mut current: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let _ = &mut current;
    for a in &j.acts {
        let aj = joined_act_job(base, a.flags.clone());
        if a.kind == JoinedKind::ScopeBegin {
            let answer = answer_scope_begin(&aj, data, plan, landing)?;
            let Answer::RecordVerb { out: o, .. } = answer else {
                return None;
            };
            out.extend_from_slice(&o);
            continue;
        }
        let spec = parse_update(
            &aj,
            Function::RecordScopeUpdate,
            unit_text::ACT_SCOPE_UPDATE,
            &SCOPE_PARTS,
        )
        .ok()?;
        let (before, now) = if spec.part == b"refs" {
            let old_refs = logical_refs(old_rec.as_ref(), &current);
            let new_refs = refs_value(
                &old_refs,
                &spec,
                data,
                Function::RecordScopeUpdate,
                unit_text::ACT_SCOPE_UPDATE,
                unit_text::NEXT_SET_ADDRESS,
                &address,
            )
            .ok()?;
            set_logical_refs(&mut current, &new_refs);
            (display_refs(&old_refs), display_refs(&new_refs))
        } else {
            let old = logical_value(old_rec.as_ref(), &current, spec.part);
            let new_val = apply_text_form(
                &old,
                &spec,
                Function::RecordScopeUpdate,
                unit_text::ACT_SCOPE_UPDATE,
                &address,
                &address,
            )
            .ok()?;
            set_logical(&mut current, spec.part, new_val.clone());
            (display_one(&old), display_one(&new_val))
        };
        let answer = if before == now {
            unit_text::update_answer_unchanged(
                &address, spec.part, &before, &now, &refs, false, None,
            )
        } else if spec.reason.not_said() {
            unit_text::scope_update_answer_not_said(
                &address, spec.part, &before, &now, &refs, false, None,
            )
        } else {
            unit_text::scope_update_answer(
                &address,
                spec.part,
                spec.reason.wrong(),
                spec.reason.why(),
                &before,
                &now,
                &refs,
                None,
                false,
                None,
            )
        };
        out.extend_from_slice(&answer);
    }
    if j.acts.len() >= 2 {
        out.extend_from_slice(&unit_text::acts_landed(j.acts.len()));
    }
    if let Some(g) = stamp_gate(
        base,
        data,
        Function::RecordScopeUpdate,
        unit_text::ACT_SCOPE_UPDATE,
    )
    .ok()?
    {
        out.extend_from_slice(&g);
    }
    Some(record_answer(Function::RecordScopeUpdate, out, Vec::new()))
}

/// Answer `ctx unit scope update` after its landing.
pub fn answer_scope_update(
    job: &RecordJob,
    data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let function = Function::RecordScopeUpdate;
    let act: &[u8] = unit_text::ACT_SCOPE_UPDATE;
    let (unit, scope_op) = scope_operands(job)?;
    let parts: Vec<&[u8]> = SCOPE_PARTS.to_vec();
    let spec = parse_update(job, function, act, &parts).ok()?;
    let filled = scope_op.is_none();
    let scope = if let Some(s) = scope_op.as_deref() {
        s.to_vec()
    } else {
        let prefix = unit_prefix(&unit, b"scope");
        let mut found = None;
        for k in prefix_keys(data, &prefix) {
            let bytes = data_bytes(data, &k)?;
            let rec = crate::store_text::parse(&bytes).ok()?;
            if rec.value(b"status") == b"in_hand" {
                found = Some(k.rsplit(|&c| c == b'/').next().unwrap_or(&k).to_vec());
            }
        }
        found?
    };
    let key = crate::unit_records::record_name(&[&unit, b"scope", &scope]);
    let address = scope_address(&unit, &scope);
    let old_bytes = data_bytes(data, &key)?;
    let old_rec = crate::store_text::parse(&old_bytes).ok()?;
    let new_bytes = plan
        .put(&crate::contract::Key::new(key.clone()))
        .map(<[u8]>::to_vec)
        .unwrap_or_else(|| old_bytes.clone());
    let new_rec = crate::store_text::parse(&new_bytes).ok()?;
    let old_lines = parse_plan(
        old_rec
            .field(b"plan")
            .map(|f| &f.body[..])
            .unwrap_or_default(),
    )
    .ok()?;
    let new_lines = parse_plan(
        new_rec
            .field(b"plan")
            .map(|f| &f.body[..])
            .unwrap_or_default(),
    )
    .ok()?;
    let mut turned: Option<Vec<u8>> = None;
    let (before, now) = if spec.part == b"plan" {
        let line_raw = spec.line?;
        let n = plan_line_number(line_raw)?;
        if n == 0 || n > old_lines.len() || n > new_lines.len() {
            return None;
        }
        let o = &old_lines[n - 1];
        let w = &new_lines[n - 1];
        if matches!(spec.form, UpdateForm::Set(v) if v == b"ticked" || v == b"unticked") {
            if old_rec.value(b"status") == b"waiting" && o.ticked && !w.ticked {
                turned = Some(scope.clone());
            }
            (
                unit_text::plan_line_mark(o.ticked, &o.text),
                unit_text::plan_line_mark(w.ticked, &w.text),
            )
        } else {
            (o.text.clone(), w.text.clone())
        }
    } else if spec.part == b"refs" {
        (list_refs(&old_rec), list_refs(&new_rec))
    } else {
        (
            line_or_none(&old_rec, spec.part),
            line_or_none(&new_rec, spec.part),
        )
    };
    let refs = referrers(data, &address);
    let gate = stamp_gate(job, data, Function::RecordScopeUpdate, act).ok()?;
    let unchanged = plan.put(&crate::contract::Key::new(key.clone())).is_none();
    let out = if unchanged {
        unit_text::update_answer_unchanged(
            &address,
            spec.part,
            &before,
            &now,
            &refs,
            filled,
            gate.as_deref(),
        )
    } else if spec.reason.not_said() {
        unit_text::scope_update_answer_not_said(
            &address,
            spec.part,
            &before,
            &now,
            &refs,
            filled,
            gate.as_deref(),
        )
    } else {
        unit_text::scope_update_answer(
            &address,
            spec.part,
            spec.reason.wrong(),
            spec.reason.why(),
            &before,
            &now,
            &refs,
            turned.as_deref(),
            filled,
            gate.as_deref(),
        )
    };
    Some(record_answer(Function::RecordScopeUpdate, out, Vec::new()))
}

fn list_refs(rec: &Record) -> Vec<u8> {
    let values = rec
        .field(b"ref")
        .map(|f| f.values.clone())
        .unwrap_or_default();
    if values.is_empty() {
        b"none".to_vec()
    } else {
        values.join(&b", "[..])
    }
}

fn line_or_none(rec: &Record, name: &[u8]) -> Vec<u8> {
    let v = rec.value(name);
    if v.is_empty() {
        b"none".to_vec()
    } else {
        v
    }
}
