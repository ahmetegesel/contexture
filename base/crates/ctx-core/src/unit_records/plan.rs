//! Family one: `ctx unit plan add` and `ctx unit plan tick`. A plan edit appends lines or ticks
//! them; a ticked-twice request answers rc 0 with no write; a plan edit turns a waiting scope in
//! hand when it changes the plan.

use crate::contract::{
    Answer, Data, Decision, Function, HookTell, Landing, Plan, Unit, ERR_ENTITY_NOT_FOUND,
    ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION,
};
use crate::job::RecordJob;
use crate::record_write::plan::RecordPlan;
use crate::store_text::Action;
use crate::unit_records::scope::{is_closed, load_ctx, stamp_gate, stamp_plan};
use crate::unit_records::stamp::resolve_stamp;
use crate::unit_records::{
    builtin_refs, emit_plan, hook_scope_in_hand, parse_plan, plan_fields, record_answer,
    refuse_text, scope_missing, scope_status, status_of, PlanBase, PlanLine, ScopeRec,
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

fn unit_slug(op: &[u8]) -> Option<Vec<u8>> {
    let slug = op.strip_prefix(b"unit#").unwrap_or(op);
    if slug.contains(&b'/') {
        return None;
    }
    Unit::new(slug).ok().map(|_| slug.to_vec())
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

/// Split the plan acts' operands: a unit slug with an optional scope operand, or one full scope
/// address `unit#<unit>/scope/<scope>` in operand 0.
fn scope_operands(job: &RecordJob) -> Option<(Vec<u8>, Option<Vec<u8>>)> {
    let op0 = job.operand(0)?;
    if let Some(rest) = op0.strip_prefix(b"unit#") {
        if let Some(at) = rest.windows(7).position(|w| w == b"/scope/") {
            let unit = &rest[..at];
            let scope = &rest[at + 7..];
            if Unit::new(unit).is_ok()
                && !scope.is_empty()
                && !scope.contains(&b'/')
                && job.operand(1).is_none()
            {
                return Some((unit.to_vec(), Some(scope.to_vec())));
            }
        }
    }
    Some((unit_slug(op0)?, job.operand(1).map(<[u8]>::to_vec)))
}
fn find_scope<'a>(scopes: &'a [ScopeRec], name: &[u8]) -> Option<&'a ScopeRec> {
    scopes.iter().find(|s| s.name == name)
}

fn line_tokens(job: &RecordJob) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for value in job.flag_values(b"line") {
        for part in value.split(|&c| c == b',') {
            let t = part.trim_ascii();
            if !t.is_empty() {
                out.push(t.to_vec());
            }
        }
    }
    out
}

fn fill_answer_scope(data: &Data, unit: &[u8], operand: Option<&[u8]>) -> Option<(Vec<u8>, bool)> {
    if let Some(s) = operand {
        return Some((s.to_vec(), false));
    }
    let prefix = unit_prefix(unit, b"scope");
    let mut scopes = Vec::new();
    for k in prefix_keys(data, &prefix) {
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
    match crate::unit_records::in_hand(&scopes) {
        crate::unit_records::InHand::One(n) => Some((n, true)),
        _ => None,
    }
}

// ---------------------------------------------------------------- plan add

/// Decide `ctx unit plan add`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_plan_add(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordPlanAdd;
    let act: &[u8] = unit_text::ACT_PLAN_ADD;
    let Some((unit, scope_operand)) = scope_operands(job) else {
        let op = job.operand(0).unwrap_or(b"");
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::bad_name(act, op, b"unit"),
        );
    };
    let mut added: Vec<Vec<u8>> = Vec::new();
    for raw in job.flag_values(b"line") {
        for line in raw.split(|&c| c == b'\n') {
            if line.is_empty() {
                return refuse_text(
                    function,
                    ERR_INVALID_ARGUMENT,
                    unit_text::plan_add_empty_line(),
                );
            }
            added.push(line.to_vec());
        }
    }
    if added.is_empty() {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::plan_add_no_line(),
        );
    }
    let ctx = match load_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    let next_none = unit_text::plan_add_fill_next(&unit);
    let next_side = next_none.clone();
    let (scope, _filled) = match crate::unit_records::scope::fill_scope(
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
            scope_missing(act, &scope, &unit, true),
        );
    };
    if is_closed(&ctx) {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::closed_unit(&unit),
        );
    }
    let status = status_of(&rec.rec);
    if matches!(status.as_slice(), b"concluded" | b"dropped") {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            scope_status(
                act,
                &scope,
                &status_display_of(&status),
                unit_text::REOPEN_FIRST.to_vec(),
            ),
        );
    }
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let mut lines = match parse_plan(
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
    for text in &added {
        lines.push(PlanLine {
            text: text.clone(),
            ticked: false,
        });
    }
    let mut actions = vec![Action::Block(b"plan".to_vec(), emit_plan(&lines))];
    let turned = status == b"waiting";
    if turned {
        actions.push(Action::Set(b"status".to_vec(), b"in_hand".to_vec()));
    }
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
    let hooks = if turned {
        vec![hook_scope_in_hand(&unit, &scope)]
    } else {
        Vec::new()
    };
    done(plans, hooks)
}

fn status_display_of(status: &[u8]) -> Vec<u8> {
    unit_text::status_word(status)
}

/// Answer `ctx unit plan add` after its landing.
pub fn answer_plan_add(
    job: &RecordJob,
    data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let (unit, scope_op) = scope_operands(job)?;
    let (scope, filled) = fill_answer_scope(data, &unit, scope_op.as_deref())?;
    let key = crate::unit_records::record_name(&[&unit, b"scope", &scope]);
    let old_bytes = data_bytes(data, &key)?;
    let old_rec = crate::store_text::parse(&old_bytes).ok()?;
    let new_bytes = plan
        .put(&crate::contract::Key::new(key.clone()))
        .map(<[u8]>::to_vec)
        .unwrap_or_else(|| old_bytes.clone());
    let new_rec = crate::store_text::parse(&new_bytes).ok()?;
    let lines = parse_plan(
        new_rec
            .field(b"plan")
            .map(|f| &f.body[..])
            .unwrap_or_default(),
    )
    .ok()?;
    let shown: Vec<(bool, Vec<u8>)> = lines.iter().map(|l| (l.ticked, l.text.clone())).collect();
    let added: usize = job
        .flag_values(b"line")
        .iter()
        .map(|raw| raw.split(|&c| c == b'\n').filter(|l| !l.is_empty()).count())
        .sum();
    let turned = old_rec.value(b"status") == b"waiting" && new_rec.value(b"status") == b"in_hand";
    let gate = stamp_gate(job, data, Function::RecordPlanAdd, unit_text::ACT_PLAN_ADD).ok()?;
    let out = unit_text::plan_add_answer(
        &unit,
        &scope,
        filled,
        added,
        turned,
        &shown,
        gate.as_deref(),
    );
    Some(record_answer(Function::RecordPlanAdd, out, Vec::new()))
}

// ---------------------------------------------------------------- plan tick

/// Decide `ctx unit plan tick`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_plan_tick(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordPlanTick;
    let act: &[u8] = unit_text::ACT_PLAN_TICK;
    let Some((unit, scope_operand)) = scope_operands(job) else {
        let op = job.operand(0).unwrap_or(b"");
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::bad_name(act, op, b"unit"),
        );
    };
    let tokens = line_tokens(job);
    if tokens.is_empty() {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::plan_tick_no_line(),
        );
    }
    let ctx = match load_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    let next_none = unit_text::plan_tick_fill_next(&unit);
    let next_side = next_none.clone();
    let (scope, _filled) = match crate::unit_records::scope::fill_scope(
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
            scope_missing(act, &scope, &unit, true),
        );
    };
    if is_closed(&ctx) {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::closed_unit(&unit),
        );
    }
    let status = status_of(&rec.rec);
    if matches!(status.as_slice(), b"concluded" | b"dropped") {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            scope_status(
                act,
                &scope,
                &status_display_of(&status),
                unit_text::REOPEN_FIRST.to_vec(),
            ),
        );
    }
    let mut lines = match parse_plan(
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
    let mut numbers: Vec<usize> = Vec::new();
    for t in &tokens {
        let text = match std::str::from_utf8(t) {
            Ok(s) => s,
            Err(_) => {
                return refuse_text(
                    function,
                    ERR_INVALID_ARGUMENT,
                    unit_text::plan_tick_not_in(&scope, t, &unit),
                );
            }
        };
        let Some(n) = (!text.is_empty() && text.bytes().all(|c| c.is_ascii_digit()))
            .then(|| text.parse::<usize>().ok())
            .flatten()
        else {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::plan_tick_not_in(&scope, t, &unit),
            );
        };
        if n == 0 || n > lines.len() {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::plan_tick_not_in(&scope, t, &unit),
            );
        }
        numbers.push(n);
    }
    let all_ticked = numbers.iter().all(|&n| lines[n - 1].ticked);
    if all_ticked {
        return Decision::Planned(Plan::default());
    }
    for &n in &numbers {
        lines[n - 1].ticked = true;
    }
    let turned = status == b"waiting";
    let mut actions = vec![Action::Block(b"plan".to_vec(), emit_plan(&lines))];
    if turned {
        actions.push(Action::Set(b"status".to_vec(), b"in_hand".to_vec()));
    }
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let now = job.now.as_slice();
    let today = job.today.as_slice();
    let refs = builtin_refs(&rec.rec, &ctx.scope_decl);
    let label = unit_text::plan_line_part(&tokens);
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
    let mut plans = Vec::new();
    match plan_fields(data, &sb, &actions, refs, None, None, Some(&label)) {
        Ok(p) => plans.push(p),
        Err(d) => return d,
    }
    match stamp_plan(data, &ctx, &stamp, function, now, today, &job.caller) {
        Ok(Some(p)) => plans.push(p),
        Ok(None) => {}
        Err(d) => return d,
    }
    let hooks = if turned {
        vec![hook_scope_in_hand(&unit, &scope)]
    } else {
        Vec::new()
    };
    done(plans, hooks)
}

/// Answer `ctx unit plan tick` after its landing.
pub fn answer_plan_tick(
    job: &RecordJob,
    data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let (unit, scope_op) = scope_operands(job)?;
    let (scope, filled) = fill_answer_scope(data, &unit, scope_op.as_deref())?;
    let tokens = line_tokens(job);
    let key = crate::unit_records::record_name(&[&unit, b"scope", &scope]);
    let old_bytes = data_bytes(data, &key)?;
    let old_rec = crate::store_text::parse(&old_bytes).ok()?;
    let new_put = plan.put(&crate::contract::Key::new(key.clone()));
    if new_put.is_none() {
        let out = unit_text::plan_tick_already(&scope, &tokens, tokens.len() > 1);
        return Some(record_answer(Function::RecordPlanTick, out, Vec::new()));
    }
    let new_bytes = new_put.map(<[u8]>::to_vec)?;
    let new_rec = crate::store_text::parse(&new_bytes).ok()?;
    let lines = parse_plan(
        new_rec
            .field(b"plan")
            .map(|f| &f.body[..])
            .unwrap_or_default(),
    )
    .ok()?;
    let shown: Vec<(bool, Vec<u8>)> = lines.iter().map(|l| (l.ticked, l.text.clone())).collect();
    let turned = old_rec.value(b"status") == b"waiting" && new_rec.value(b"status") == b"in_hand";
    let gate = stamp_gate(
        job,
        data,
        Function::RecordPlanTick,
        unit_text::ACT_PLAN_TICK,
    )
    .ok()?;
    let out = unit_text::plan_tick_answer(&scope, filled, &tokens, turned, &shown, gate.as_deref());
    Some(record_answer(Function::RecordPlanTick, out, Vec::new()))
}
