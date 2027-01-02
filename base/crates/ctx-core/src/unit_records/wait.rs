//! Family three: the wait's on, arrived, let-go, and update. Pure decisions over the job and
//! data; answers read the pre-landing data.

use crate::contract::{
    Answer, Data, Decision, Function, HookTell, Landing, Plan, ERR_ENTITY_EXISTS,
    ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION,
};
use crate::job::RecordJob;
use crate::record_write::plan::RecordPlan;
use crate::store_text::{Action, Record};
use crate::unit_records::finding::{
    build_settle_answer, plan_settle, settle_turn_hook, SettleDraft,
};
use crate::unit_records::stamp::resolve_stamp;
use crate::unit_records::update::{apply_text_form, granular_of, parse_update, UpdateForm};
use crate::unit_records::{
    builtin_refs, check_address_ref, display_scopes, finding_address, need_decl, need_unit_ctx,
    need_value, parsed, plan_fields, plan_granular, record_answer, record_name, record_unit_op,
    referrers, referrers_ensure, refuse_text, resolve_one_scope, resolved_ref_form, scope_address,
    scope_part_of_missing, scopes_from_data, split_csv, stored_finding_name, wait_address,
    PlanBase, ScopeRec,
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

fn prefix_keys_of(data: &Data, prefix: &[u8]) -> Vec<Vec<u8>> {
    let k = crate::contract::Key::new(prefix.to_vec());
    match data.prefix(&k) {
        Some(crate::contract::ListAnswer::Keys(keys)) => keys.clone(),
        _ => Vec::new(),
    }
}

fn resolve_about(scopes: &[ScopeRec], unit: &[u8], raw: &[u8]) -> Result<Vec<Vec<u8>>, Vec<u8>> {
    if raw == b"none" {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for item in raw.split(|&c| c == b',') {
        let v = item.trim_ascii();
        if v.is_empty() {
            continue;
        }
        if let Some(s) = scopes.iter().find(|s| s.name == v) {
            out.push(scope_address(unit, &s.name));
        } else if let Some(rest) = v.strip_prefix(&scope_address(unit, b"")[..]) {
            if scopes.iter().any(|s| s.name == rest) {
                out.push(scope_address(unit, rest));
            } else {
                return Err(v.to_vec());
            }
        } else {
            return Err(v.to_vec());
        }
    }
    Ok(out)
}

struct WaitRec {
    id: Vec<u8>,
    key: Vec<u8>,
    bytes: Vec<u8>,
    rec: Record,
}

fn resolve_wait(
    data: &Data,
    unit: &[u8],
    raw: &[u8],
    function: Function,
    act: &[u8],
) -> Result<Option<WaitRec>, Decision> {
    let id: Vec<u8> = if let Some(rest) = raw.strip_prefix(b"unit#") {
        let Some(pos) = rest.iter().position(|&c| c == b'/') else {
            return Ok(None);
        };
        let owner = &rest[..pos];
        let tail = &rest[pos + 1..];
        if owner != unit {
            return Ok(None);
        }
        let Some(w) = tail.strip_prefix(b"wait/") else {
            return Ok(None);
        };
        if w.is_empty() || w.contains(&b'/') {
            return Ok(None);
        }
        w.to_vec()
    } else {
        if raw.is_empty() || raw.contains(&b'/') {
            return Ok(None);
        }
        raw.to_vec()
    };
    let key = record_name(&[unit, b"wait", &id]);
    let Some(bytes) = need_value(data, &key, function)? else {
        return Ok(None);
    };
    let rec = parsed(&bytes, function, act)?;
    Ok(Some(WaitRec {
        id,
        key,
        bytes,
        rec,
    }))
}

fn labels(addrs: &[Vec<u8>]) -> Vec<Vec<u8>> {
    display_scopes(addrs)
}

// ---------------------------------------------------------------- on

/// Decide `ctx unit wait on`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_wait_on(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordWaitOn;
    let act: &[u8] = unit_text::ACT_WAIT_ON;
    let unit = match record_unit_op(job, function, act) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let Some(on) = job.flag(b"on").filter(|v| !v.is_empty()) else {
        return refuse_text(function, ERR_INVALID_ARGUMENT, unit_text::wait_on_no_on());
    };
    let Some(for_what) = job.flag(b"for").filter(|v| !v.is_empty()) else {
        return refuse_text(function, ERR_INVALID_ARGUMENT, unit_text::wait_on_no_for());
    };
    if !job.has_flag(b"about") {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::wait_on_no_about(),
        );
    }
    let raw_about = job.flag(b"about").unwrap_or(b"");
    if raw_about.is_empty() {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::wait_on_no_about(),
        );
    }
    let ctx = match need_unit_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    if crate::unit_records::scope::is_closed(&ctx) {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::closed_unit(&unit),
        );
    }
    let about = match crate::unit_records::resolve_scopes(&ctx, &unit, raw_about) {
        Ok(v) => v,
        Err(item) => {
            return refuse_text(
                function,
                ERR_ENTITY_NOT_FOUND,
                unit_text::about_missing(act, &item, &unit),
            )
        }
    };
    let mut child: Option<Vec<u8>> = None;
    if let Some(raw) = job.flag(b"child") {
        let full = raw.strip_prefix(b"unit#").unwrap_or(raw);
        let mut lane_prefix = unit.clone();
        lane_prefix.extend_from_slice(b"/lane/");
        let lane: &[u8] = full.strip_prefix(&lane_prefix[..]).unwrap_or(raw);
        let lane_key = record_name(&[&unit, b"lane", lane]);
        let exists = match need_value(data, &lane_key, function) {
            Ok(v) => v.is_some(),
            Err(d) => return d,
        };
        if lane.is_empty() || lane.contains(&b'/') || !exists {
            return refuse_text(
                function,
                ERR_ENTITY_NOT_FOUND,
                unit_text::wait_on_lane_missing(lane, &unit),
            );
        }
        let mut addr = b"unit#".to_vec();
        addr.extend_from_slice(&lane_key);
        child = Some(addr);
    }
    let wait_decl = match need_decl(data, b"unit", &[b"unit", b"wait"], function, act) {
        Ok(d) => d,
        Err(d) => return d,
    };
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let now = job.now.as_slice();
    let today = job.today.as_slice();
    let (_, wait_key) =
        match crate::unit_records::mint_generated(data, &unit, b"wait", b'w', function, act) {
            Ok(v) => v,
            Err(d) => return d,
        };
    let mut actions = vec![
        Action::Set(b"on".to_vec(), on.to_vec()),
        Action::Set(b"for".to_vec(), for_what.to_vec()),
        Action::Set(b"status".to_vec(), b"open".to_vec()),
    ];
    for a in &about {
        actions.push(Action::Add(b"about".to_vec(), a.clone()));
    }
    if let Some(c) = &child {
        actions.push(Action::Set(b"child".to_vec(), c.clone()));
    }
    let wb = PlanBase {
        function,
        module: b"unit",
        decl: &wait_decl,
        record_name: &wait_key,
        old: None,
        unit: &unit,
        scope: Some(&wait_key),
        now,
        today,
        caller: &job.caller,
    };
    let mut plans = Vec::new();
    match plan_fields(data, &wb, &actions, Vec::new(), None, None, None) {
        Ok(p) => plans.push(p),
        Err(d) => return d,
    }
    match crate::unit_records::scope::stamp_plan(
        data,
        &ctx,
        &stamp,
        function,
        now,
        today,
        &job.caller,
    ) {
        Ok(Some(p)) => plans.push(p),
        Ok(None) => {}
        Err(d) => return d,
    }
    done(plans, Vec::new())
}

/// Answer `ctx unit wait on` after its landing.
pub fn answer_wait_on(
    job: &RecordJob,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = record_unit_op(job, Function::RecordWaitOn, unit_text::ACT_WAIT_ON).ok()?;
    let on = job.flag(b"on")?;
    let for_what = job.flag(b"for")?;
    let scopes = scopes_from_data(data, &unit);
    let raw_about = job.flag(b"about").unwrap_or(b"none");
    let about = resolve_about(&scopes, &unit, raw_about).ok()?;
    let prefix = record_name(&[&unit, b"wait", b""]);
    let keys = prefix_keys_of(data, &prefix);
    let n = crate::unit_records::max_generated(&keys, b'w');
    let mut id = b"w".to_vec();
    id.extend_from_slice(n.to_string().as_bytes());
    let gate = crate::unit_records::scope::stamp_gate(
        job,
        data,
        Function::RecordWaitOn,
        unit_text::ACT_WAIT_ON,
    )
    .ok()?;
    let out = unit_text::wait_on_answer(&unit, &id, on, for_what, &labels(&about), gate.as_deref());
    Some(record_answer(Function::RecordWaitOn, out, Vec::new()))
}

// ---------------------------------------------------------------- arrived

fn finding_draft_from_job(
    job: &RecordJob,
    data: &Data,
    ctx: &crate::unit_records::scope::Ctx,
    unit: &[u8],
    name: &[u8],
    function: Function,
) -> Result<SettleDraft, Decision> {
    let act: &[u8] = unit_text::ACT_FINDING_SETTLE;
    let statement = match job.flag(b"statement").filter(|v| !v.is_empty()) {
        Some(v) => v.to_vec(),
        None => {
            return Err(refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::finding_no_statement(act),
            ))
        }
    };
    let mut digests_raw = Vec::new();
    for v in job.flag_values(b"digests") {
        for item in split_csv(v) {
            if !item.is_empty() {
                digests_raw.push(item);
            }
        }
    }
    let reason = job
        .flag(b"reason")
        .filter(|v| !v.is_empty())
        .map(<[u8]>::to_vec);
    if reason.is_none() && digests_raw.is_empty() {
        return Err(refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::finding_needs_reason(act),
        ));
    }
    let (settled_addr, _filled) = if job.has_flag(b"in") {
        let value = job.flag(b"in").unwrap_or(b"");
        let Some((_n, a)) = resolve_one_scope(ctx, unit, value) else {
            return Err(refuse_text(
                function,
                ERR_ENTITY_NOT_FOUND,
                unit_text::finding_in_missing(act, value, unit),
            ));
        };
        (Some(a), false)
    } else {
        match crate::unit_records::in_hand(&ctx.scopes) {
            crate::unit_records::InHand::None => (None, false),
            crate::unit_records::InHand::One(n) => {
                let a = scope_address(unit, &n);
                (Some(a), true)
            }
            crate::unit_records::InHand::Several(names) => {
                return Err(refuse_text(
                    function,
                    ERR_INVALID_TRANSITION,
                    unit_text::side_by_side(
                        b"settle",
                        &names,
                        unit_text::NEXT_SAY_WHERE_SETTLED.to_vec(),
                    ),
                ))
            }
        }
    };
    let mut refs = Vec::new();
    for raw in job.flag_values(b"ref") {
        if raw.is_empty() {
            continue;
        }
        let canon = check_address_ref(data, raw, function, act, b"--ref", unit_text::NEXT_REF)?;
        refs.push(canon);
    }
    Ok(SettleDraft {
        name: name.to_vec(),
        statement,
        reason,
        ruled_out: job
            .flag(b"ruled-out")
            .filter(|v| !v.is_empty())
            .map(<[u8]>::to_vec),
        said_by: job
            .flag(b"said-by")
            .filter(|v| !v.is_empty())
            .map(<[u8]>::to_vec),
        digests_raw,
        refs,
        settled_addr,
        details: job
            .flag(b"details")
            .filter(|v| !v.is_empty())
            .map(<[u8]>::to_vec),
        replaced: Vec::new(),
    })
}

/// Decide `ctx unit wait arrived`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_wait_arrived(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordWaitArrived;
    let act: &[u8] = unit_text::ACT_WAIT_ARRIVED;
    let unit = match record_unit_op(job, function, act) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let ctx = match need_unit_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    let raw_wait = job.operand(1).unwrap_or(b"");
    let wait = match resolve_wait(data, &unit, raw_wait, function, act) {
        Ok(Some(w)) => w,
        Ok(None) => {
            return refuse_text(
                function,
                ERR_ENTITY_NOT_FOUND,
                unit_text::wait_missing(act, raw_wait, &unit),
            )
        }
        Err(d) => return d,
    };
    if crate::unit_records::scope::is_closed(&ctx) {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::closed_unit(&unit),
        );
    }
    if wait.rec.value(b"status") != b"open" {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::wait_not_open(act, &wait.id, &unit, unit_text::NEXT_NOTHING_TO_ARRIVE),
        );
    }
    let ride = job.operand(2).filter(|v| !v.is_empty()).map(<[u8]>::to_vec);
    let what_flag = job.has_flag(b"what");
    let what = job.flag(b"what");
    if what_flag && what.is_some_and(|v| v.is_empty()) {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::wait_arrived_empty_what(),
        );
    }
    if ride.is_none() && what.filter(|v| !v.is_empty()).is_none() {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::wait_arrived_no_what(),
        );
    }
    let mut finding_plans = Vec::new();
    let mut finding_addr: Option<Vec<u8>> = None;
    let mut turn_hook: Option<HookTell> = None;
    if let Some(given) = &ride {
        let Some(name) = stored_finding_name(given) else {
            return refuse_text(
                Function::RecordFindingSettle,
                ERR_INVALID_ARGUMENT,
                unit_text::finding_bad_name(unit_text::ACT_FINDING_SETTLE, given),
            );
        };
        let fkey = record_name(&[&unit, b"finding", &name]);
        match need_value(data, &fkey, function) {
            Err(d) => return d,
            Ok(Some(_)) => {
                return refuse_text(
                    Function::RecordFindingSettle,
                    ERR_ENTITY_EXISTS,
                    unit_text::finding_exists(
                        unit_text::ACT_FINDING_SETTLE,
                        &name,
                        &unit,
                        unit_text::NEXT_SETTLE_EXISTS.to_vec(),
                    ),
                );
            }
            Ok(None) => {}
        }
        let draft = match finding_draft_from_job(
            job,
            data,
            &ctx,
            &unit,
            &name,
            Function::RecordFindingSettle,
        ) {
            Ok(d) => d,
            Err(d) => return d,
        };
        let now = job.now.as_slice();
        let today = job.today.as_slice();
        finding_plans = match plan_settle(
            data,
            &ctx,
            &unit,
            Function::RecordFindingSettle,
            unit_text::ACT_FINDING_SETTLE,
            now,
            today,
            &draft,
            &job.caller,
        ) {
            Ok(p) => p,
            Err(d) => return d,
        };
        turn_hook = settle_turn_hook(&ctx, &unit, draft.settled_addr.as_deref());
        finding_addr = Some(finding_address(&unit, &name));
    }
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let read_at: Vec<u8> = match job.flag(b"read-at") {
        Some(v) if !v.is_empty() => match check_address_ref(
            data,
            v,
            function,
            act,
            b"--read-at",
            unit_text::NEXT_READ_AT,
        ) {
            Ok(c) => c,
            Err(d) => return d,
        },
        _ => finding_addr
            .clone()
            .unwrap_or_else(|| wait_address(&unit, &wait.id)),
    };
    let wait_decl = match need_decl(data, b"unit", &[b"unit", b"wait"], function, act) {
        Ok(d) => d,
        Err(d) => return d,
    };
    let now = job.now.as_slice();
    let today = job.today.as_slice();
    let mut actions = vec![
        Action::Set(b"status".to_vec(), b"arrived".to_vec()),
        Action::Set(b"read_at".to_vec(), read_at),
    ];
    if let Some(w) = what.filter(|v| !v.is_empty()) {
        actions.push(Action::Set(b"what".to_vec(), w.to_vec()));
    }
    if let Some(f) = &finding_addr {
        actions.push(Action::Set(b"finding".to_vec(), f.clone()));
    }
    let wb = PlanBase {
        function,
        module: b"unit",
        decl: &wait_decl,
        record_name: &wait.key,
        old: Some(&wait.bytes),
        unit: &unit,
        scope: Some(&wait.key),
        now,
        today,
        caller: &job.caller,
    };
    let mut plans = Vec::new();
    match crate::unit_records::plan_fields_unwalked(data, &wb, &actions, Vec::new()) {
        Ok(p) => plans.push(p),
        Err(d) => return d,
    }
    plans.extend(finding_plans);
    match crate::unit_records::scope::stamp_plan(
        data,
        &ctx,
        &stamp,
        function,
        now,
        today,
        &job.caller,
    ) {
        Ok(Some(p)) => plans.push(p),
        Ok(None) => {}
        Err(d) => return d,
    }
    done(plans, turn_hook.into_iter().collect())
}

/// Answer `ctx unit wait arrived` after its landing.
pub fn answer_wait_arrived(
    job: &RecordJob,
    data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let function = Function::RecordWaitArrived;
    let act: &[u8] = unit_text::ACT_WAIT_ARRIVED;
    let unit = record_unit_op(job, function, act).ok()?;
    let raw_wait = job.operand(1)?;
    let wait = resolve_wait(data, &unit, raw_wait, function, act).ok()??;
    let ride = job.operand(2).filter(|v| !v.is_empty()).map(<[u8]>::to_vec);
    let explicit_read_at = job.flag(b"read-at").filter(|v| !v.is_empty());
    let ride_stored = match &ride {
        Some(given) => Some(stored_finding_name(given)?),
        None => None,
    };
    let read_at: Vec<u8> = match explicit_read_at {
        Some(v) => resolved_ref_form(data, v, function),
        None => match &ride_stored {
            Some(n) => finding_address(&unit, n),
            None => wait_address(&unit, &wait.id),
        },
    };
    let what = job.flag(b"what").filter(|v| !v.is_empty());
    let closed = labels(&wait.rec.values(b"about"));
    let gate =
        crate::unit_records::scope::stamp_gate(job, data, Function::RecordWaitArrived, act).ok()?;
    if let (Some(given), Some(name)) = (&ride, &ride_stored) {
        let finding_defaulted = explicit_read_at.is_none();
        let head = unit_text::wait_arrived_answer(
            &wait.id,
            &wait.rec.value(b"on"),
            what,
            Some(name),
            finding_defaulted,
            &closed,
            &read_at,
            None,
        );
        let settle = build_settle_answer(job, data, plan, &unit, name, given, false, None, None)?;
        let mut out = head;
        out.extend_from_slice(&settle);
        out.extend_from_slice(&unit_text::two_acts_landed());
        if let Some(g) = gate {
            out.extend_from_slice(&g);
        }
        return Some(record_answer(function, out, Vec::new()));
    }
    let out = unit_text::wait_arrived_answer(
        &wait.id,
        &wait.rec.value(b"on"),
        what,
        None,
        false,
        &closed,
        &read_at,
        gate.as_deref(),
    );
    Some(record_answer(function, out, Vec::new()))
}

// ---------------------------------------------------------------- let go

/// Decide `ctx unit wait let-go`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_wait_let_go(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordWaitLetGo;
    let act: &[u8] = unit_text::ACT_WAIT_LET_GO;
    let unit = match record_unit_op(job, function, act) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let Some(why) = job.flag(b"why").filter(|v| !v.is_empty()) else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::wait_let_go_reason(),
        );
    };
    let ctx = match need_unit_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    if crate::unit_records::scope::is_closed(&ctx) {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::closed_unit(&unit),
        );
    }
    let raw_wait = job.operand(1).unwrap_or(b"");
    let wait = match resolve_wait(data, &unit, raw_wait, function, act) {
        Ok(Some(w)) => w,
        Ok(None) => {
            return refuse_text(
                function,
                ERR_ENTITY_NOT_FOUND,
                unit_text::wait_missing(act, raw_wait, &unit),
            )
        }
        Err(d) => return d,
    };
    if wait.rec.value(b"status") != b"open" {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::wait_not_open(act, &wait.id, &unit, unit_text::NEXT_NOTHING_TO_LET_GO),
        );
    }
    let wait_decl = match need_decl(data, b"unit", &[b"unit", b"wait"], function, act) {
        Ok(d) => d,
        Err(d) => return d,
    };
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let now = job.now.as_slice();
    let today = job.today.as_slice();
    let actions = vec![
        Action::Set(b"status".to_vec(), b"let_go".to_vec()),
        Action::Set(b"why".to_vec(), why.to_vec()),
    ];
    let wb = PlanBase {
        function,
        module: b"unit",
        decl: &wait_decl,
        record_name: &wait.key,
        old: Some(&wait.bytes),
        unit: &unit,
        scope: Some(&wait.key),
        now,
        today,
        caller: &job.caller,
    };
    let mut plans = Vec::new();
    match plan_fields(data, &wb, &actions, Vec::new(), None, Some(why), None) {
        Ok(p) => plans.push(p),
        Err(d) => return d,
    }
    match crate::unit_records::scope::stamp_plan(
        data,
        &ctx,
        &stamp,
        function,
        now,
        today,
        &job.caller,
    ) {
        Ok(Some(p)) => plans.push(p),
        Ok(None) => {}
        Err(d) => return d,
    }
    done(plans, Vec::new())
}

/// Answer `ctx unit wait let-go` after its landing.
pub fn answer_wait_let_go(
    job: &RecordJob,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let function = Function::RecordWaitLetGo;
    let act: &[u8] = unit_text::ACT_WAIT_LET_GO;
    let unit = record_unit_op(job, function, act).ok()?;
    let why = job.flag(b"why")?;
    let raw_wait = job.operand(1)?;
    let wait = resolve_wait(data, &unit, raw_wait, function, act).ok()??;
    let closed = labels(&wait.rec.values(b"about"));
    let gate =
        crate::unit_records::scope::stamp_gate(job, data, Function::RecordWaitLetGo, act).ok()?;
    let out = unit_text::wait_let_go_answer(
        &wait.id,
        &wait.rec.value(b"on"),
        why,
        &closed,
        gate.as_deref(),
    );
    Some(record_answer(function, out, Vec::new()))
}

// ---------------------------------------------------------------- update

const WAIT_PARTS: [&[u8]; 7] = [
    b"on", b"for", b"about", b"what", b"read_at", b"finding", b"why",
];

/// Decide `ctx unit wait update`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_wait_update(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordWaitUpdate;
    let act: &[u8] = unit_text::ACT_WAIT_UPDATE;
    let unit = match record_unit_op(job, function, act) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let raw_wait = job.operand(1).unwrap_or(b"");
    let ctx = match need_unit_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    let wait = match resolve_wait(data, &unit, raw_wait, function, act) {
        Ok(Some(w)) => w,
        Ok(None) => {
            return refuse_text(
                function,
                ERR_ENTITY_NOT_FOUND,
                unit_text::wait_missing(act, raw_wait, &unit),
            )
        }
        Err(d) => return d,
    };
    let parts: Vec<&[u8]> = WAIT_PARTS.to_vec();
    let spec = match parse_update(job, function, act, &parts) {
        Ok(s) => s,
        Err(d) => return d,
    };
    if crate::unit_records::scope::is_closed(&ctx) && !spec.reason.wrong() {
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
    let wait_decl = match need_decl(data, b"unit", &[b"unit", b"wait"], function, act) {
        Ok(d) => d,
        Err(d) => return d,
    };
    let now = job.now.as_slice();
    let today = job.today.as_slice();
    let address = wait_address(&unit, &wait.id);
    let mut plans = Vec::new();
    let b = PlanBase {
        function,
        module: b"unit",
        decl: &wait_decl,
        record_name: &wait.key,
        old: Some(&wait.bytes),
        unit: &unit,
        scope: Some(&wait.key),
        now,
        today,
        caller: &job.caller,
    };
    match spec.part {
        b"on" | b"read_at" | b"finding" => {
            let UpdateForm::Set(v) = spec.form else {
                return refuse_text(
                    function,
                    ERR_INVALID_ARGUMENT,
                    unit_text::update_set_only(act, spec.part),
                );
            };
            if spec.part == b"read_at" || spec.part == b"finding" {
                let canon = match check_address_ref(
                    data,
                    v,
                    function,
                    act,
                    b"--set",
                    unit_text::NEXT_SET_DROP_IT,
                ) {
                    Ok(c) => c,
                    Err(d) => return d,
                };
                let refs = builtin_refs(&wait.rec, &wait_decl);
                let actions = vec![Action::Set(spec.part.to_vec(), canon)];
                match plan_fields(
                    data,
                    &b,
                    &actions,
                    refs,
                    Some(spec.reason.change()),
                    Some(spec.reason.why()),
                    Some(spec.part),
                ) {
                    Ok(p) => plans.push(p),
                    Err(d) => return d,
                }
            } else {
                let refs = builtin_refs(&wait.rec, &wait_decl);
                let actions = vec![Action::Set(spec.part.to_vec(), v.to_vec())];
                match plan_fields(
                    data,
                    &b,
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
        }
        b"about" => {
            let UpdateForm::Set(v) = spec.form else {
                return refuse_text(
                    function,
                    ERR_INVALID_ARGUMENT,
                    unit_text::update_set_only(act, spec.part),
                );
            };
            let about = match crate::unit_records::resolve_scopes(&ctx, &unit, v) {
                Ok(a) => a,
                Err(item) => {
                    return refuse_text(
                        function,
                        ERR_ENTITY_NOT_FOUND,
                        scope_part_of_missing(act, &item, &unit),
                    )
                }
            };
            let refs = builtin_refs(&wait.rec, &wait_decl);
            let mut actions = vec![Action::Unset(b"about".to_vec())];
            for a in &about {
                actions.push(Action::Add(b"about".to_vec(), a.clone()));
            }
            match plan_fields(
                data,
                &b,
                &actions,
                refs,
                Some(spec.reason.change()),
                Some(spec.reason.why()),
                Some(b"about"),
            ) {
                Ok(p) => plans.push(p),
                Err(d) => return d,
            }
        }
        b"for" | b"what" | b"why" => {
            let old = wait.rec.value(spec.part);
            if let Err(d) = apply_text_form(&old, &spec, function, act, &address, &address) {
                return d;
            }
            match plan_granular(
                data,
                &b,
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
    match crate::unit_records::scope::stamp_plan(
        data,
        &ctx,
        &stamp,
        function,
        now,
        today,
        &job.caller,
    ) {
        Ok(Some(p)) => plans.push(p),
        Ok(None) => {}
        Err(d) => return d,
    }
    done(plans, Vec::new())
}

/// Answer `ctx unit wait update` after its landing.
pub fn answer_wait_update(
    job: &RecordJob,
    data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let function = Function::RecordWaitUpdate;
    let act: &[u8] = unit_text::ACT_WAIT_UPDATE;
    let unit = record_unit_op(job, function, act).ok()?;
    let raw_wait = job.operand(1)?;
    let parts: Vec<&[u8]> = WAIT_PARTS.to_vec();
    let spec = parse_update(job, function, act, &parts).ok()?;
    let wait = resolve_wait(data, &unit, raw_wait, function, act).ok()??;
    let new_bytes = plan
        .put(&crate::contract::Key::new(wait.key.clone()))
        .map(<[u8]>::to_vec)
        .unwrap_or_else(|| wait.bytes.clone());
    let new_rec = crate::store_text::parse(&new_bytes).ok()?;
    let (before, after) = match spec.part {
        b"about" => {
            let about_show = |rec: &Record| {
                let l = labels(&rec.values(b"about"));
                if l.is_empty() {
                    unit_text::no_scope_label()
                } else {
                    unit_text::join_labels(&l)
                }
            };
            (about_show(&wait.rec), about_show(&new_rec))
        }
        _ => (
            line_or_none(&wait.rec, spec.part),
            line_or_none(&new_rec, spec.part),
        ),
    };
    let address = wait_address(&unit, &wait.id);
    let refs = referrers(data, &address);
    let gate =
        crate::unit_records::scope::stamp_gate(job, data, Function::RecordWaitUpdate, act).ok()?;
    let unchanged = plan
        .put(&crate::contract::Key::new(wait.key.clone()))
        .is_none();
    let out = if unchanged {
        unit_text::update_answer_unchanged(
            &address,
            spec.part,
            &before,
            &after,
            &refs,
            false,
            gate.as_deref(),
        )
    } else {
        unit_text::update_answer(
            &address,
            spec.part,
            spec.reason.wrong(),
            spec.reason.why(),
            &before,
            &after,
            &refs,
            None,
            gate.as_deref(),
        )
    };
    Some(record_answer(function, out, Vec::new()))
}

fn line_or_none(rec: &Record, name: &[u8]) -> Vec<u8> {
    let v = rec.value(name);
    if v.is_empty() {
        b"none".to_vec()
    } else {
        v
    }
}
