//! Family three: the finding's settle, replace, withdraw, and update. Pure decisions over the job
//! and data; answers read the pre-landing data and the plan's landing bytes.

use crate::contract::{
    Answer, Data, Decision, Function, HookTell, Landing, Plan, ERR_ENTITY_EXISTS,
    ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION,
};
use crate::job::{JoinedRecordJob, RecordJob};
use crate::record_write::mechanical::Change;
use crate::record_write::plan::RecordPlan;
use crate::store_text::{Action, Record};
use crate::unit_records::stamp::resolve_stamp;
use crate::unit_records::update::{
    apply_text_form, granular_of, parse_update, refs_value, UpdateForm,
};
use crate::unit_records::{
    builtin_refs, check_address_ref, display_list, display_scopes, entry_address, finding_address,
    hook_scope_in_hand, in_hand, load_prefix, need_decl, need_unit_ctx, need_value, note_address,
    parsed, plan_fields, plan_granular, record_answer, record_name, record_unit_op, referrers,
    referrers_ensure, refuse_text, resolve_one_scope, scope_address, scope_label,
    scope_part_of_missing, scopes_from_data, split_csv, InHand, PlanBase, ScopeRec,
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

/// The stored name of a finding from any given spelling: plain ASCII letters are upper-cased,
/// every maximal run of bytes that are neither ASCII letters nor ASCII digits becomes one
/// underscore, leading and trailing underscores are dropped, and `None` when nothing remains.
pub fn stored_finding_name(given: &[u8]) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::new();
    let mut separator = false;
    for &c in given {
        if c.is_ascii_alphanumeric() {
            if separator && !out.is_empty() {
                out.push(b'_');
            }
            separator = false;
            out.push(c.to_ascii_uppercase());
        } else {
            separator = true;
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn given_when_differs<'a>(stored: &[u8], given: &'a [u8]) -> Option<&'a [u8]> {
    (given != stored).then_some(given)
}

fn raw_digests(job: &RecordJob) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for v in job.flag_values(b"digests") {
        for item in split_csv(v) {
            if !item.is_empty() {
                out.push(item);
            }
        }
    }
    out
}

fn raw_replaces(job: &RecordJob) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for v in job.flag_values(b"replaces") {
        for item in split_csv(v) {
            if !item.is_empty() {
                out.push(item);
            }
        }
    }
    out
}

fn value_of(data: &Data, key: &[u8]) -> Option<Vec<u8>> {
    let k = crate::contract::Key::new(key.to_vec());
    match data.value(&k) {
        Some(crate::contract::Fetched::Value(v)) => Some(v.to_vec()),
        _ => None,
    }
}

fn prefix_keys_of(data: &Data, prefix: &[u8]) -> Vec<Vec<u8>> {
    let k = crate::contract::Key::new(prefix.to_vec());
    match data.prefix(&k) {
        Some(crate::contract::ListAnswer::Keys(keys)) => keys.clone(),
        _ => Vec::new(),
    }
}

pub(crate) struct DigestTarget {
    pub address: Vec<u8>,
    pub key: Vec<u8>,
    pub is_entry: bool,
    pub bytes: Vec<u8>,
    pub rec: Record,
}

fn resolve_digest(
    data: &Data,
    unit: &[u8],
    item: &[u8],
    function: Function,
    act: &[u8],
) -> Result<Option<DigestTarget>, Decision> {
    if let Some(rest) = item.strip_prefix(b"unit#") {
        let Some(slash) = rest.iter().position(|&c| c == b'/') else {
            return Ok(None);
        };
        let owner = &rest[..slash];
        let tail = &rest[slash + 1..];
        if owner != unit {
            return Ok(None);
        }
        if let Some(id) = tail.strip_prefix(b"note/") {
            if id.is_empty() || id.contains(&b'/') {
                return Ok(None);
            }
            let key = record_name(&[unit, b"note", id]);
            let Some(bytes) = need_value(data, &key, function)? else {
                return Ok(None);
            };
            let rec = parsed(&bytes, function, act)?;
            return Ok(Some(DigestTarget {
                address: note_address(unit, id),
                key,
                is_entry: false,
                bytes,
                rec,
            }));
        }
        if let Some(slug) = tail.strip_prefix(b"entry/") {
            if slug.is_empty() || slug.contains(&b'/') {
                return Ok(None);
            }
            let key = record_name(&[unit, b"entry", slug]);
            let Some(bytes) = need_value(data, &key, function)? else {
                return Ok(None);
            };
            let rec = parsed(&bytes, function, act)?;
            return Ok(Some(DigestTarget {
                address: entry_address(unit, slug),
                key,
                is_entry: true,
                bytes,
                rec,
            }));
        }
        return Ok(None);
    }
    if item.is_empty() || item.contains(&b'/') {
        return Ok(None);
    }
    let nkey = record_name(&[unit, b"note", item]);
    if let Some(bytes) = need_value(data, &nkey, function)? {
        let rec = parsed(&bytes, function, act)?;
        return Ok(Some(DigestTarget {
            address: note_address(unit, item),
            key: nkey,
            is_entry: false,
            bytes,
            rec,
        }));
    }
    let ekey = record_name(&[unit, b"entry", item]);
    if let Some(bytes) = need_value(data, &ekey, function)? {
        let rec = parsed(&bytes, function, act)?;
        return Ok(Some(DigestTarget {
            address: entry_address(unit, item),
            key: ekey,
            is_entry: true,
            bytes,
            rec,
        }));
    }
    Ok(None)
}

fn resolve_digest_quiet(data: &Data, unit: &[u8], item: &[u8]) -> Option<DigestTarget> {
    if let Some(rest) = item.strip_prefix(b"unit#") {
        let slash = rest.iter().position(|&c| c == b'/')?;
        let owner = &rest[..slash];
        let tail = &rest[slash + 1..];
        if owner != unit {
            return None;
        }
        if let Some(id) = tail.strip_prefix(b"note/") {
            let key = record_name(&[unit, b"note", id]);
            let bytes = value_of(data, &key)?;
            let rec = crate::store_text::parse(&bytes).ok()?;
            return Some(DigestTarget {
                address: note_address(unit, id),
                key,
                is_entry: false,
                bytes,
                rec,
            });
        }
        if let Some(slug) = tail.strip_prefix(b"entry/") {
            let key = record_name(&[unit, b"entry", slug]);
            let bytes = value_of(data, &key)?;
            let rec = crate::store_text::parse(&bytes).ok()?;
            return Some(DigestTarget {
                address: entry_address(unit, slug),
                key,
                is_entry: true,
                bytes,
                rec,
            });
        }
        return None;
    }
    let nkey = record_name(&[unit, b"note", item]);
    if let Some(bytes) = value_of(data, &nkey) {
        let rec = crate::store_text::parse(&bytes).ok()?;
        return Some(DigestTarget {
            address: note_address(unit, item),
            key: nkey,
            is_entry: false,
            bytes,
            rec,
        });
    }
    let ekey = record_name(&[unit, b"entry", item]);
    if let Some(bytes) = value_of(data, &ekey) {
        let rec = crate::store_text::parse(&bytes).ok()?;
        return Some(DigestTarget {
            address: entry_address(unit, item),
            key: ekey,
            is_entry: true,
            bytes,
            rec,
        });
    }
    None
}

fn digest_display_item(target: &DigestTarget, scopes: &[ScopeRec]) -> Vec<u8> {
    let mut out = if target.is_entry {
        target.address.clone()
    } else {
        target
            .key
            .rsplit(|&c| c == b'/')
            .next()
            .unwrap_or(&target.key)
            .to_vec()
    };
    if target.rec.value(b"status") != b"in_front" {
        let left = target.rec.value(b"left_why");
        let reason = if !left.is_empty() {
            left
        } else {
            unit_text::left_label()
        };
        out.extend_from_slice(&unit_text::already_out(&reason));
    } else if !target.is_entry && !target.rec.values(b"about").is_empty() {
        let all_closed = target.rec.values(b"about").iter().all(|a| {
            let name = scope_label(a);
            scopes.iter().find(|s| s.name == name).is_some_and(|s| {
                matches!(s.rec.value(b"status").as_slice(), b"concluded" | b"dropped")
            })
        });
        if all_closed {
            let last = target
                .rec
                .values(b"about")
                .last()
                .map(|a| scope_label(a))
                .unwrap_or_default();
            out.extend_from_slice(&unit_text::already_out_left_with(&last));
        }
    }
    out
}

type ResolvedScope = (Option<Vec<u8>>, Option<Vec<u8>>, bool);

fn resolved_scope(
    job: &RecordJob,
    ctx: &crate::unit_records::scope::Ctx,
    unit: &[u8],
    side_act: &[u8],
    function: Function,
    act: &[u8],
) -> Result<ResolvedScope, Decision> {
    if job.has_flag(b"in") {
        let value = job.flag(b"in").unwrap_or(b"");
        let Some((name, addr)) = resolve_one_scope(ctx, unit, value) else {
            return Err(refuse_text(
                function,
                ERR_ENTITY_NOT_FOUND,
                unit_text::finding_in_missing(act, value, unit),
            ));
        };
        return Ok((Some(name), Some(addr), false));
    }
    match in_hand(&ctx.scopes) {
        InHand::None => Ok((None, None, false)),
        InHand::One(name) => {
            let addr = scope_address(unit, &name);
            Ok((Some(name), Some(addr), true))
        }
        InHand::Several(names) => Err(refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::side_by_side(side_act, &names, unit_text::NEXT_SAY_WHERE_SETTLED.to_vec()),
        )),
    }
}

/// The draft of a new finding shared by settle, replace, and wait arrived riding a finding.
pub(crate) struct SettleDraft {
    pub name: Vec<u8>,
    pub statement: Vec<u8>,
    pub reason: Option<Vec<u8>>,
    pub ruled_out: Option<Vec<u8>>,
    pub said_by: Option<Vec<u8>>,
    pub digests_raw: Vec<Vec<u8>>,
    pub refs: Vec<Vec<u8>>,
    pub settled_addr: Option<Vec<u8>>,
    pub details: Option<Vec<u8>>,
    pub replaced: Vec<Vec<u8>>,
}

/// The actual settle plan builder with the clock and today from the job.
#[expect(clippy::too_many_arguments, reason = "the pinned decision inputs")]
pub(crate) fn plan_settle(
    data: &Data,
    ctx: &crate::unit_records::scope::Ctx,
    unit: &[u8],
    function: Function,
    act: &[u8],
    now: &[u8],
    today: &[u8],
    draft: &SettleDraft,
    caller: &crate::job::Caller,
) -> Result<Vec<RecordPlan>, Decision> {
    let finding_decl = need_decl(data, b"unit", &[b"unit", b"finding"], function, act)?;
    let note_decl = need_decl(data, b"unit", &[b"unit", b"note"], function, act)?;
    let mut digest_targets = Vec::new();
    for raw in &draft.digests_raw {
        match resolve_digest(data, unit, raw, function, act)? {
            Some(t) => digest_targets.push(t),
            None => {
                return Err(refuse_text(
                    function,
                    ERR_ENTITY_NOT_FOUND,
                    unit_text::finding_digests_missing(act, raw, unit),
                ))
            }
        }
    }
    let note_prefix = record_name(&[unit, b"note", b""]);
    let _ = load_prefix(data, &note_prefix, function, act)?;

    let mut plans = Vec::new();
    let finding_key = record_name(&[unit, b"finding", &draft.name]);
    let new_address = finding_address(unit, &draft.name);
    let mut actions = vec![
        Action::Set(b"statement".to_vec(), draft.statement.clone()),
        Action::Set(b"status".to_vec(), b"stands".to_vec()),
    ];
    if let Some(s) = &draft.said_by {
        actions.push(Action::Set(b"said_by".to_vec(), s.clone()));
    }
    if let Some(r) = &draft.reason {
        actions.push(Action::Set(b"reason".to_vec(), r.clone()));
    }
    if let Some(r) = &draft.ruled_out {
        actions.push(Action::Set(b"ruled_out".to_vec(), r.clone()));
    }
    if let Some(addr) = &draft.settled_addr {
        actions.push(Action::Set(b"settled_in".to_vec(), addr.clone()));
    }
    if let Some(details) = &draft.details {
        actions.push(Action::Block(b"details".to_vec(), details.clone()));
    }
    for t in &digest_targets {
        actions.push(Action::Add(b"digests".to_vec(), t.address.clone()));
    }
    let fb = PlanBase {
        function,
        module: b"unit",
        decl: &finding_decl,
        record_name: &finding_key,
        old: None,
        unit,
        scope: Some(&finding_key),
        now,
        today,
        caller,
    };
    plans.push(plan_fields(
        data,
        &fb,
        &actions,
        draft.refs.clone(),
        None,
        None,
        None,
    )?);

    // Replaced findings: each becomes replaced with the new successor address.
    for old_name in &draft.replaced {
        let key = record_name(&[unit, b"finding", old_name]);
        let Some(bytes) = need_value(data, &key, function)? else {
            return Err(refuse_text(
                function,
                ERR_ENTITY_NOT_FOUND,
                unit_text::finding_replace_missing_name(old_name, unit),
            ));
        };
        let rec = parsed(&bytes, function, act)?;
        let olds_refs = builtin_refs(&rec, &finding_decl);
        let actions = vec![
            Action::Set(b"status".to_vec(), b"replaced".to_vec()),
            Action::Set(b"successor".to_vec(), new_address.clone()),
        ];
        let ob = PlanBase {
            function,
            module: b"unit",
            decl: &finding_decl,
            record_name: &key,
            old: Some(&bytes),
            unit,
            scope: Some(&key),
            now,
            today,
            caller,
        };
        plans.push(crate::unit_records::plan_fields_unwalked(
            data, &ob, &actions, olds_refs,
        )?);
    }

    // Digested notes and old entries leave the front in the same write.
    for t in &digest_targets {
        if t.rec.value(b"status") != b"in_front" {
            continue;
        }
        let decl = if t.is_entry {
            need_decl(data, b"unit", &[b"unit", b"entry"], function, act)?
        } else {
            note_decl.clone()
        };
        let old_refs = builtin_refs(&t.rec, &decl);
        let left = unit_text::digested_by_finding(&draft.name);
        let actions = vec![
            Action::Set(b"status".to_vec(), b"digested".to_vec()),
            Action::Set(b"left_why".to_vec(), left),
        ];
        let db = PlanBase {
            function,
            module: b"unit",
            decl: &decl,
            record_name: &t.key,
            old: Some(&t.bytes),
            unit,
            scope: Some(&t.key),
            now,
            today,
            caller,
        };
        plans.push(plan_fields(
            data, &db, &actions, old_refs, None, None, None,
        )?);
    }

    // A finding settled in a waiting scope turns that scope in hand.
    if let Some(addr) = &draft.settled_addr {
        if let Some(scope) = ctx
            .scopes
            .iter()
            .find(|s| &scope_address(unit, &s.name) == addr)
        {
            if scope.rec.value(b"status") == b"waiting" {
                let refs = builtin_refs(&scope.rec, &ctx.scope_decl);
                let actions = vec![Action::Set(b"status".to_vec(), b"in_hand".to_vec())];
                let sb = PlanBase {
                    function,
                    module: b"unit",
                    decl: &ctx.scope_decl,
                    record_name: &scope.key,
                    old: Some(&scope.bytes),
                    unit,
                    scope: Some(&scope.key),
                    now,
                    today,
                    caller,
                };
                plans.push(plan_fields(data, &sb, &actions, refs, None, None, None)?);
            }
        }
    }
    Ok(plans)
}

/// The `scope-in-hand` tell when a finding settled in a waiting scope turns that scope in hand.
pub(crate) fn settle_turn_hook(
    ctx: &crate::unit_records::scope::Ctx,
    unit: &[u8],
    settled_addr: Option<&[u8]>,
) -> Option<HookTell> {
    let addr = settled_addr?;
    let scope = ctx
        .scopes
        .iter()
        .find(|s| scope_address(unit, &s.name) == addr)?;
    (scope.rec.value(b"status") == b"waiting").then(|| hook_scope_in_hand(unit, &scope.name))
}

// ---------------------------------------------------------------- settle

fn settle_decide_impl(
    job: &RecordJob,
    data: &Data,
    function: Function,
    act: &[u8],
    replace: bool,
) -> Decision {
    let unit = match record_unit_op(job, function, act) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let given = job.operand(1).unwrap_or(b"").to_vec();
    let raw_replaced = if replace {
        raw_replaces(job)
    } else {
        Vec::new()
    };
    if replace && raw_replaced.is_empty() {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::finding_replace_no_replaces(),
        );
    }
    let ctx = match need_unit_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    let Some(name) = stored_finding_name(&given) else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::finding_bad_name(act, &given),
        );
    };
    let key = record_name(&[&unit, b"finding", &name]);
    match need_value(data, &key, function) {
        Err(d) => return d,
        Ok(Some(_)) => {
            let next: Vec<u8> = if replace {
                unit_text::NEXT_PICK_ANOTHER.to_vec()
            } else {
                unit_text::NEXT_SETTLE_EXISTS.to_vec()
            };
            return refuse_text(
                function,
                ERR_ENTITY_EXISTS,
                unit_text::finding_exists(act, &name, &unit, next),
            );
        }
        Ok(None) => {}
    }
    if crate::unit_records::scope::is_closed(&ctx) {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::closed_unit(&unit),
        );
    }
    let statement = match job.flag(b"statement").filter(|v| !v.is_empty()) {
        Some(v) => v.to_vec(),
        None => {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::finding_no_statement(act),
            )
        }
    };
    let digests_raw = raw_digests(job);
    let mut reason = job
        .flag(b"reason")
        .filter(|v| !v.is_empty())
        .map(<[u8]>::to_vec);
    if reason.is_none() && digests_raw.is_empty() {
        if job.has_flag(crate::unit_records::ALIAS_NOT_SAID_FLAG) {
            reason = Some(crate::unit_records::NOT_SAID.to_vec());
        } else {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::finding_needs_reason(act),
            );
        }
    }
    let side_act: &[u8] = if replace {
        unit_text::ACT_FINDING_REPLACE
    } else {
        b"settle"
    };
    let (_settled_name, settled_addr, _filled) =
        match resolved_scope(job, &ctx, &unit, side_act, function, act) {
            Ok(v) => v,
            Err(d) => return d,
        };
    let mut replaced: Vec<Vec<u8>> = Vec::new();
    if replace {
        for old in &raw_replaced {
            let exact = record_name(&[&unit, b"finding", old]);
            let stored = match need_value(data, &exact, function) {
                Err(d) => return d,
                Ok(Some(_)) => old.clone(),
                Ok(None) => match stored_finding_name(old) {
                    Some(s) => s,
                    None => {
                        return refuse_text(
                            function,
                            ERR_INVALID_ARGUMENT,
                            unit_text::finding_bad_name(act, old),
                        )
                    }
                },
            };
            let okey = record_name(&[&unit, b"finding", &stored]);
            match need_value(data, &okey, function) {
                Err(d) => return d,
                Ok(None) => {
                    return refuse_text(
                        function,
                        ERR_ENTITY_NOT_FOUND,
                        unit_text::finding_replace_missing_name(&stored, &unit),
                    )
                }
                Ok(Some(_)) => {}
            }
            replaced.push(stored);
        }
    }
    let mut refs = Vec::new();
    for raw in job.flag_values(b"ref") {
        if raw.is_empty() {
            continue;
        }
        let canon = match check_address_ref(data, raw, function, act, b"--ref", unit_text::NEXT_REF)
        {
            Ok(c) => c,
            Err(d) => return d,
        };
        refs.push(canon);
    }
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let draft = SettleDraft {
        name,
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
        replaced,
    };
    let now = job.now.as_slice();
    let today = job.today.as_slice();
    let mut plans = match plan_settle(
        data,
        &ctx,
        &unit,
        function,
        act,
        now,
        today,
        &draft,
        &job.caller,
    ) {
        Ok(p) => p,
        Err(d) => return d,
    };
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
    let hooks: Vec<HookTell> = settle_turn_hook(&ctx, &unit, draft.settled_addr.as_deref())
        .into_iter()
        .collect();
    done(plans, hooks)
}

/// Decide `ctx unit finding settle`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_finding_settle(job: &RecordJob, data: &Data) -> Decision {
    settle_decide_impl(
        job,
        data,
        Function::RecordFindingSettle,
        unit_text::ACT_FINDING_SETTLE,
        false,
    )
}

/// Answer `ctx unit finding settle` after its landing.
pub fn answer_finding_settle(
    job: &RecordJob,
    data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = record_unit_op(
        job,
        Function::RecordFindingSettle,
        unit_text::ACT_FINDING_SETTLE,
    )
    .ok()?;
    let given = job.operand(1)?.to_vec();
    let name = stored_finding_name(&given)?;
    let gate = crate::unit_records::scope::stamp_gate(
        job,
        data,
        Function::RecordFindingSettle,
        unit_text::ACT_FINDING_SETTLE,
    )
    .ok()?;
    let out = build_settle_answer(
        job,
        data,
        plan,
        &unit,
        &name,
        &given,
        false,
        None,
        gate.as_deref(),
    )?;
    let _ = Function::RecordFindingSettle;
    Some(record_answer(
        Function::RecordFindingSettle,
        out,
        Vec::new(),
    ))
}

/// The shared settle/replace answer builder: standalone and the joined wait arrived ride.
#[expect(clippy::too_many_arguments, reason = "the shared answer inputs")]
pub(crate) fn build_settle_answer(
    job: &RecordJob,
    data: &Data,
    _plan: &Plan,
    unit: &[u8],
    name: &[u8],
    given: &[u8],
    replace: bool,
    replaced_override: Option<&[Vec<u8>]>,
    gate: Option<&[u8]>,
) -> Option<Vec<u8>> {
    let statement = job.flag(b"statement")?.to_vec();
    let scopes = scopes_from_data(data, unit);
    let (settled_name, settled_addr, filled) = if job.has_flag(b"in") {
        let value = job.flag(b"in").unwrap_or(b"");
        let (n, a) = resolve_one_scope_quiet(&scopes, unit, value)?;
        (Some(n), Some(a), false)
    } else {
        match in_hand(&scopes) {
            InHand::One(n) => {
                let a = scope_address(unit, &n);
                (Some(n), Some(a), true)
            }
            InHand::None => (None, None, false),
            InHand::Several(_) => return None,
        }
    };
    let reason = job.flag(b"reason").filter(|v| !v.is_empty());
    let ruled_out = job.flag(b"ruled-out").filter(|v| !v.is_empty());
    let digests_raw = raw_digests(job);
    let digests_display: Option<Vec<Vec<u8>>> = if digests_raw.is_empty() {
        None
    } else {
        let mut items = Vec::new();
        for raw in &digests_raw {
            let target = resolve_digest_quiet(data, unit, raw)?;
            items.push(digest_display_item(&target, &scopes));
        }
        Some(items)
    };
    let mut also: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    if let Some(addr) = &settled_addr {
        let digest_keys: Vec<Vec<u8>> = digests_raw
            .iter()
            .filter_map(|raw| resolve_digest_quiet(data, unit, raw).map(|t| t.key))
            .collect();
        let prefix = record_name(&[unit, b"note", b""]);
        for key in prefix_keys_of(data, &prefix) {
            if digest_keys.contains(&key) {
                continue;
            }
            let Some(bytes) = value_of(data, &key) else {
                continue;
            };
            let Ok(rec) = crate::store_text::parse(&bytes) else {
                continue;
            };
            if rec.value(b"status") != b"in_front" {
                continue;
            }
            if !rec.values(b"about").iter().any(|a| a == addr) {
                continue;
            }
            let id = key.rsplit(|&c| c == b'/').next().unwrap_or(&key).to_vec();
            also.push((id, rec.value(b"text")));
        }
    }
    let turned = settled_addr.as_ref().is_some_and(|addr| {
        scopes
            .iter()
            .find(|s| &scope_address(unit, &s.name) == addr)
            .is_some_and(|s| s.rec.value(b"status") == b"waiting")
    });
    if replace {
        let replaced: Vec<Vec<u8>> = match replaced_override {
            Some(r) => r.to_vec(),
            None => raw_replaces(job)
                .iter()
                .map(|old| {
                    let exact = record_name(&[unit, b"finding", old]);
                    if value_of(data, &exact).is_some() {
                        old.clone()
                    } else {
                        stored_finding_name(old).unwrap_or_else(|| old.clone())
                    }
                })
                .collect(),
        };
        Some(unit_text::finding_replace_answer(
            name,
            &replaced,
            &statement,
            given_when_differs(name, given),
            settled_name.as_deref(),
            filled,
            turned,
            gate,
        ))
    } else {
        Some(unit_text::finding_settle_answer(
            name,
            &statement,
            given_when_differs(name, given),
            settled_name.as_deref(),
            filled,
            turned,
            reason,
            ruled_out,
            digests_display.as_deref(),
            &also,
            gate,
        ))
    }
}

fn resolve_one_scope_quiet(
    scopes: &[ScopeRec],
    unit: &[u8],
    raw: &[u8],
) -> Option<(Vec<u8>, Vec<u8>)> {
    if let Some(s) = scopes.iter().find(|s| s.name == raw) {
        return Some((s.name.clone(), scope_address(unit, &s.name)));
    }
    let rest = raw.strip_prefix(&scope_address(unit, b"")[..])?;
    if scopes.iter().any(|s| s.name == rest) {
        Some((rest.to_vec(), scope_address(unit, rest)))
    } else {
        None
    }
}

// ---------------------------------------------------------------- replace

/// Decide `ctx unit finding replace`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_finding_replace(job: &RecordJob, data: &Data) -> Decision {
    settle_decide_impl(
        job,
        data,
        Function::RecordFindingReplace,
        unit_text::ACT_FINDING_REPLACE,
        true,
    )
}

/// Answer `ctx unit finding replace` after its landing.
pub fn answer_finding_replace(
    job: &RecordJob,
    data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = record_unit_op(
        job,
        Function::RecordFindingReplace,
        unit_text::ACT_FINDING_REPLACE,
    )
    .ok()?;
    let given = job.operand(1)?.to_vec();
    let name = stored_finding_name(&given)?;
    let gate = crate::unit_records::scope::stamp_gate(
        job,
        data,
        Function::RecordFindingReplace,
        unit_text::ACT_FINDING_REPLACE,
    )
    .ok()?;
    let out = build_settle_answer(
        job,
        data,
        plan,
        &unit,
        &name,
        &given,
        true,
        None,
        gate.as_deref(),
    )?;
    Some(record_answer(
        Function::RecordFindingReplace,
        out,
        Vec::new(),
    ))
}

// ---------------------------------------------------------------- withdraw

/// Decide `ctx unit finding withdraw`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_finding_withdraw(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordFindingWithdraw;
    let act: &[u8] = unit_text::ACT_FINDING_WITHDRAW;
    let unit = match record_unit_op(job, function, act) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let why: Vec<u8> = match job.flag(b"why").filter(|v| !v.is_empty()) {
        Some(v) => v.to_vec(),
        None if job.has_flag(crate::unit_records::ALIAS_NOT_SAID_FLAG) => {
            crate::unit_records::NOT_SAID.to_vec()
        }
        None => {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::finding_withdraw_reason(),
            );
        }
    };
    let given = job.operand(1).unwrap_or(b"").to_vec();
    let Some(name) = stored_finding_name(&given) else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::finding_bad_name(act, &given),
        );
    };
    let ctx = match need_unit_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    let key = record_name(&[&unit, b"finding", &name]);
    let Some(bytes) = (match need_value(data, &key, function) {
        Ok(v) => v,
        Err(d) => return d,
    }) else {
        return refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            unit_text::finding_names_nothing(
                act,
                &name,
                &unit,
                unit_text::finding_check_name(&unit),
            ),
        );
    };
    let rec = match parsed(&bytes, function, act) {
        Ok(r) => r,
        Err(d) => return d,
    };
    let status = rec.value(b"status");
    if status == b"withdrawn" {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::finding_already_withdrawn(&name),
        );
    }
    if status != b"stands" {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::finding_not_standing(&name),
        );
    }
    if crate::unit_records::scope::is_closed(&ctx) {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::closed_unit(&unit),
        );
    }
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let finding_decl = match need_decl(data, b"unit", &[b"unit", b"finding"], function, act) {
        Ok(d) => d,
        Err(d) => return d,
    };
    let now = job.now.as_slice();
    let today = job.today.as_slice();
    let mut plans = Vec::new();
    let refs = builtin_refs(&rec, &finding_decl);
    let actions = vec![
        Action::Set(b"status".to_vec(), b"withdrawn".to_vec()),
        Action::Set(b"withdrawn_why".to_vec(), why.clone()),
    ];
    let b = PlanBase {
        function,
        module: b"unit",
        decl: &finding_decl,
        record_name: &key,
        old: Some(&bytes),
        unit: &unit,
        scope: Some(&key),
        now,
        today,
        caller: &job.caller,
    };
    match plan_fields(data, &b, &actions, refs, None, Some(&why), None) {
        Ok(p) => plans.push(p),
        Err(d) => return d,
    }
    // What it digested comes back in front in the same write.
    for addr in rec.values(b"digests") {
        let target = match resolve_digest(data, &unit, &addr, function, act) {
            Ok(Some(t)) => t,
            Ok(None) => continue,
            Err(d) => return d,
        };
        if target.rec.value(b"status") != b"digested" {
            continue;
        }
        let decl = match need_decl(
            data,
            b"unit",
            if target.is_entry {
                &[b"unit", b"entry"]
            } else {
                &[b"unit", b"note"]
            },
            function,
            act,
        ) {
            Ok(d) => d,
            Err(d) => return d,
        };
        let trefs = builtin_refs(&target.rec, &decl);
        let ractions = vec![
            Action::Set(b"status".to_vec(), b"in_front".to_vec()),
            Action::Unset(b"left_why".to_vec()),
        ];
        let tb = PlanBase {
            function,
            module: b"unit",
            decl: &decl,
            record_name: &target.key,
            old: Some(&target.bytes),
            unit: &unit,
            scope: Some(&target.key),
            now,
            today,
            caller: &job.caller,
        };
        match plan_fields(data, &tb, &ractions, trefs, None, None, None) {
            Ok(p) => plans.push(p),
            Err(d) => return d,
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

/// Answer `ctx unit finding withdraw` after its landing.
pub fn answer_finding_withdraw(
    job: &RecordJob,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = record_unit_op(
        job,
        Function::RecordFindingWithdraw,
        unit_text::ACT_FINDING_WITHDRAW,
    )
    .ok()?;
    let given = job.operand(1)?.to_vec();
    let name = stored_finding_name(&given)?;
    let why: &[u8] = job
        .flag(b"why")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| {
            if job.has_flag(crate::unit_records::ALIAS_NOT_SAID_FLAG) {
                crate::unit_records::NOT_SAID
            } else {
                b""
            }
        });
    let key = record_name(&[&unit, b"finding", &name]);
    let bytes = value_of(data, &key)?;
    let rec = crate::store_text::parse(&bytes).ok()?;
    let mut come_back = Vec::new();
    for addr in rec.values(b"digests") {
        let Some(target) = resolve_digest_quiet(data, &unit, &addr) else {
            continue;
        };
        let id = if target.is_entry {
            target.address.clone()
        } else {
            target
                .key
                .rsplit(|&c| c == b'/')
                .next()
                .unwrap_or(&target.key)
                .to_vec()
        };
        let about = if target.rec.values(b"about").is_empty() {
            unit_text::no_scope_label()
        } else {
            display_list(&display_scopes(&target.rec.values(b"about")))
        };
        let mut item = id;
        item.extend_from_slice(unit_text::about_suffix());
        item.extend_from_slice(&about);
        come_back.push(item);
    }
    let gate = crate::unit_records::scope::stamp_gate(
        job,
        data,
        Function::RecordFindingWithdraw,
        unit_text::ACT_FINDING_WITHDRAW,
    )
    .ok()?;
    let out = unit_text::finding_withdraw_answer(
        &name,
        why,
        &come_back,
        given_when_differs(&name, &given),
        gate.as_deref(),
    );
    Some(record_answer(
        Function::RecordFindingWithdraw,
        out,
        Vec::new(),
    ))
}

// ---------------------------------------------------------------- update

const FINDING_PARTS: [&[u8]; 8] = [
    b"statement",
    b"reason",
    b"ruled_out",
    b"details",
    b"settled_in",
    b"digests",
    b"refs",
    b"withdrawn_why",
];
const NEVER_PARTS: [&[u8]; 3] = [b"said_by", b"status", b"successor"];

fn has_new_flag(job: &RecordJob) -> bool {
    [
        b"part".as_slice(),
        b"changed",
        b"wrong",
        b"replace",
        b"with",
        b"add",
        b"set",
    ]
    .iter()
    .any(|f| job.has_flag(f))
}

fn has_old_flag(job: &RecordJob) -> bool {
    job.has_flag(b"summary") || job.has_flag(b"ref")
}

fn never_act(part: &[u8]) -> Vec<u8> {
    unit_text::finding_never_act(part)
}

/// Decide `ctx unit finding update`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_finding_update(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordFindingUpdate;
    let act: &[u8] = unit_text::ACT_FINDING_UPDATE;
    let unit = match record_unit_op(job, function, act) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let given = job.operand(1).unwrap_or(b"").to_vec();
    let Some(name) = stored_finding_name(&given) else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::finding_bad_name(act, &given),
        );
    };
    let ctx = match need_unit_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    let key = record_name(&[&unit, b"finding", &name]);
    let Some(bytes) = (match need_value(data, &key, function) {
        Ok(v) => v,
        Err(d) => return d,
    }) else {
        return refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            unit_text::finding_names_nothing(
                act,
                &name,
                &unit,
                unit_text::finding_check_name(&unit),
            ),
        );
    };
    let rec = match parsed(&bytes, function, act) {
        Ok(r) => r,
        Err(d) => return d,
    };
    let address = finding_address(&unit, &name);
    let new_flags = has_new_flag(job);
    let old_flags = has_old_flag(job);
    let closed = crate::unit_records::scope::is_closed(&ctx);
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let finding_decl = match need_decl(data, b"unit", &[b"unit", b"finding"], function, act) {
        Ok(d) => d,
        Err(d) => return d,
    };
    let now = job.now.as_slice();
    let today = job.today.as_slice();

    if old_flags && !new_flags {
        // Today's quiet alias: old flags only, changed or wrong recorded as not_said.
        if closed {
            return refuse_text(
                function,
                ERR_INVALID_TRANSITION,
                unit_text::update_closed(act, &unit),
            );
        }
        let summary = job
            .flag(b"summary")
            .filter(|v| !v.is_empty())
            .map(<[u8]>::to_vec);
        let mut refs: Vec<Vec<u8>> = Vec::new();
        for r in job.flag_values(b"ref") {
            if r.is_empty() {
                continue;
            }
            let canon =
                match check_address_ref(data, r, function, act, b"--ref", unit_text::NEXT_REF) {
                    Ok(c) => c,
                    Err(d) => return d,
                };
            refs.push(canon);
        }
        if summary.is_none() && refs.is_empty() {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::update_no_part(act),
            );
        }
        if let Err(d) = referrers_ensure(data, function, act) {
            return d;
        }
        let old_builtin = builtin_refs(&rec, &finding_decl);
        let mut actions = Vec::new();
        if let Some(s) = &summary {
            actions.push(Action::Set(b"statement".to_vec(), s.clone()));
        }
        let new_refs = if job.has_flag(b"ref") {
            refs
        } else {
            old_builtin
        };
        let part: &[u8] = if summary.is_some() {
            b"statement"
        } else {
            b"refs"
        };
        let b = PlanBase {
            function,
            module: b"unit",
            decl: &finding_decl,
            record_name: &key,
            old: Some(&bytes),
            unit: &unit,
            scope: Some(&key),
            now,
            today,
            caller: &job.caller,
        };
        let mut plans = match plan_fields(data, &b, &actions, new_refs, None, None, Some(part)) {
            Ok(p) => vec![p],
            Err(d) => return d,
        };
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
        return done(plans, Vec::new());
    }

    // The new verb.
    let part_flag = job.flag(b"part").unwrap_or(b"");
    let is_never = NEVER_PARTS.contains(&part_flag);
    let spec = if is_never {
        None
    } else {
        let parts: Vec<&[u8]> = FINDING_PARTS.to_vec();
        match parse_update(job, function, act, &parts) {
            Ok(s) => Some(s),
            Err(d) => return d,
        }
    };
    if let Some(part) = spec.as_ref().map(|s| s.part) {
        if closed && !spec.as_ref().is_some_and(|s| s.reason.wrong()) {
            return refuse_text(
                function,
                ERR_INVALID_TRANSITION,
                unit_text::update_closed(act, &unit),
            );
        }
        let _ = part;
    } else if is_never {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::finding_never_changes(part_flag, &address, &never_act(part_flag)),
        );
    }
    let Some(spec) = spec else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::update_no_part(act),
        );
    };
    if closed && !spec.reason.wrong() {
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::update_closed(act, &unit),
        );
    }
    if let Err(d) = referrers_ensure(data, function, act) {
        return d;
    }
    let mut plans = Vec::new();
    match spec.part {
        b"statement" | b"reason" | b"ruled_out" | b"details" | b"withdrawn_why" => {
            let old = rec.value(spec.part);
            if let Err(d) = apply_text_form(&old, &spec, function, act, &address, &address) {
                return d;
            }
            let b = PlanBase {
                function,
                module: b"unit",
                decl: &finding_decl,
                record_name: &key,
                old: Some(&bytes),
                unit: &unit,
                scope: Some(&key),
                now,
                today,
                caller: &job.caller,
            };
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
        b"settled_in" => {
            let UpdateForm::Set(v) = spec.form else {
                return refuse_text(
                    function,
                    ERR_INVALID_ARGUMENT,
                    unit_text::update_set_only(act, spec.part),
                );
            };
            let actions = if v == b"none" {
                vec![Action::Unset(b"settled_in".to_vec())]
            } else {
                let Some((_, addr)) = resolve_one_scope(&ctx, &unit, v) else {
                    return refuse_text(
                        function,
                        ERR_ENTITY_NOT_FOUND,
                        scope_part_of_missing(act, v, &unit),
                    );
                };
                vec![Action::Set(b"settled_in".to_vec(), addr)]
            };
            let refs = builtin_refs(&rec, &finding_decl);
            let b = PlanBase {
                function,
                module: b"unit",
                decl: &finding_decl,
                record_name: &key,
                old: Some(&bytes),
                unit: &unit,
                scope: Some(&key),
                now,
                today,
                caller: &job.caller,
            };
            match plan_fields(
                data,
                &b,
                &actions,
                refs,
                Some(spec.reason.change()),
                Some(spec.reason.why()),
                Some(b"settled_in"),
            ) {
                Ok(p) => plans.push(p),
                Err(d) => return d,
            }
        }
        b"digests" => {
            let UpdateForm::Set(v) = spec.form else {
                return refuse_text(
                    function,
                    ERR_INVALID_ARGUMENT,
                    unit_text::update_set_only(act, spec.part),
                );
            };
            let items: Vec<Vec<u8>> = if v == b"none" {
                Vec::new()
            } else {
                split_csv(v)
            };
            let mut new_targets: Vec<DigestTarget> = Vec::new();
            for item in &items {
                let Some(target) = (match resolve_digest(data, &unit, item, function, act) {
                    Ok(t) => t,
                    Err(d) => return d,
                }) else {
                    return refuse_text(
                        function,
                        ERR_ENTITY_NOT_FOUND,
                        unit_text::refs_missing(act, item),
                    );
                };
                new_targets.push(target);
            }
            let new_addrs: Vec<Vec<u8>> = new_targets.iter().map(|t| t.address.clone()).collect();
            let new_keys: Vec<Vec<u8>> = new_targets.iter().map(|t| t.key.clone()).collect();
            let old_addrs = rec.values(b"digests");
            let old_targets: Vec<DigestTarget> = old_addrs
                .iter()
                .filter_map(|a| resolve_digest_quiet(data, &unit, a))
                .collect();
            let old_keys: Vec<Vec<u8>> = old_targets.iter().map(|t| t.key.clone()).collect();
            let mut actions = vec![Action::Unset(b"digests".to_vec())];
            for a in &new_addrs {
                actions.push(Action::Add(b"digests".to_vec(), a.clone()));
            }
            let refs = builtin_refs(&rec, &finding_decl);
            let b = PlanBase {
                function,
                module: b"unit",
                decl: &finding_decl,
                record_name: &key,
                old: Some(&bytes),
                unit: &unit,
                scope: Some(&key),
                now,
                today,
                caller: &job.caller,
            };
            match plan_fields(
                data,
                &b,
                &actions,
                refs,
                Some(spec.reason.change()),
                Some(spec.reason.why()),
                Some(b"digests"),
            ) {
                Ok(p) => plans.push(p),
                Err(d) => return d,
            }
            // Newly digested items leave the front.
            for target in &new_targets {
                if old_keys.contains(&target.key) {
                    continue;
                }
                if target.rec.value(b"status") != b"in_front" {
                    continue;
                }
                let decl = match need_decl(
                    data,
                    b"unit",
                    if target.is_entry {
                        &[b"unit", b"entry"]
                    } else {
                        &[b"unit", b"note"]
                    },
                    function,
                    act,
                ) {
                    Ok(d) => d,
                    Err(d) => return d,
                };
                let trefs = builtin_refs(&target.rec, &decl);
                let left = unit_text::digested_by_finding(&name);
                let ractions = vec![
                    Action::Set(b"status".to_vec(), b"digested".to_vec()),
                    Action::Set(b"left_why".to_vec(), left),
                ];
                let tb = PlanBase {
                    function,
                    module: b"unit",
                    decl: &decl,
                    record_name: &target.key,
                    old: Some(&target.bytes),
                    unit: &unit,
                    scope: Some(&target.key),
                    now,
                    today,
                    caller: &job.caller,
                };
                match plan_fields(data, &tb, &ractions, trefs, None, None, None) {
                    Ok(p) => plans.push(p),
                    Err(d) => return d,
                }
            }
            // Removed items this finding digested come back in front.
            for target in &old_targets {
                if new_keys.contains(&target.key) {
                    continue;
                }
                let expected_left = unit_text::digested_by_finding(&name);
                if target.rec.value(b"status") != b"digested"
                    || target.rec.value(b"left_why") != expected_left
                {
                    continue;
                }
                let decl = match need_decl(
                    data,
                    b"unit",
                    if target.is_entry {
                        &[b"unit", b"entry"]
                    } else {
                        &[b"unit", b"note"]
                    },
                    function,
                    act,
                ) {
                    Ok(d) => d,
                    Err(d) => return d,
                };
                let trefs = builtin_refs(&target.rec, &decl);
                let ractions = vec![
                    Action::Set(b"status".to_vec(), b"in_front".to_vec()),
                    Action::Unset(b"left_why".to_vec()),
                ];
                let tb = PlanBase {
                    function,
                    module: b"unit",
                    decl: &decl,
                    record_name: &target.key,
                    old: Some(&target.bytes),
                    unit: &unit,
                    scope: Some(&target.key),
                    now,
                    today,
                    caller: &job.caller,
                };
                match plan_fields(data, &tb, &ractions, trefs, None, None, None) {
                    Ok(p) => plans.push(p),
                    Err(d) => return d,
                }
            }
        }
        b"refs" => {
            let old_refs = builtin_refs(&rec, &finding_decl);
            let new_refs = match refs_value(
                &old_refs,
                &spec,
                data,
                function,
                act,
                unit_text::NEXT_SET_DROP_IT,
                &address,
            ) {
                Ok(r) => r,
                Err(d) => return d,
            };
            let b = PlanBase {
                function,
                module: b"unit",
                decl: &finding_decl,
                record_name: &key,
                old: Some(&bytes),
                unit: &unit,
                scope: Some(&key),
                now,
                today,
                caller: &job.caller,
            };
            match plan_fields(
                data,
                &b,
                &[],
                new_refs,
                Some(spec.reason.change()),
                Some(spec.reason.why()),
                Some(b"refs"),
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

// ---------------------------------------------------------------- joined finding update

fn joined_act_job(base: &RecordJob, flags: Vec<crate::job::RecordFlag>) -> RecordJob {
    let mut job = base.clone();
    job.flags = flags;
    job.stdin = Vec::new();
    job
}

/// Decide a joined finding update: the old summary and refs together, or old flags and new
/// flags together. Every act is validated first and all land as one record write, one version
/// and one trace.
///
/// # Errors
///
/// Returns the first act's refusal, landing nothing.
pub fn decide_finding_update_join(j: &JoinedRecordJob, data: &Data) -> Decision {
    let base = &j.job;
    let function = Function::RecordFindingUpdate;
    let act: &[u8] = unit_text::ACT_FINDING_UPDATE;
    let unit = match record_unit_op(base, function, act) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let given = base.operand(1).unwrap_or(b"").to_vec();
    let Some(name) = stored_finding_name(&given) else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::finding_bad_name(act, &given),
        );
    };
    let ctx = match need_unit_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    let key = record_name(&[&unit, b"finding", &name]);
    let Some(bytes) = (match need_value(data, &key, function) {
        Ok(v) => v,
        Err(d) => return d,
    }) else {
        return refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            unit_text::finding_names_nothing(
                act,
                &name,
                &unit,
                unit_text::finding_check_name(&unit),
            ),
        );
    };
    let rec = match parsed(&bytes, function, act) {
        Ok(r) => r,
        Err(d) => return d,
    };
    let address = finding_address(&unit, &name);
    let closed = crate::unit_records::scope::is_closed(&ctx);
    let finding_decl = match need_decl(data, b"unit", &[b"unit", b"finding"], function, act) {
        Ok(d) => d,
        Err(d) => return d,
    };
    if let Err(d) = referrers_ensure(data, function, act) {
        return d;
    }
    let now = base.now.as_slice();
    let today = base.today.as_slice();
    let mut actions: Vec<Action> = Vec::new();
    let mut final_refs: Option<Vec<Vec<u8>>> = None;
    let mut digest_targets: Option<Vec<DigestTarget>> = None;
    let mut changes: Vec<(Change, Vec<u8>, Vec<u8>)> = Vec::new();
    for a in &j.acts {
        let aj = joined_act_job(base, a.flags.clone());
        let part_flag = aj.flag(b"part").unwrap_or(b"");
        if NEVER_PARTS.contains(&part_flag) {
            return refuse_text(
                function,
                ERR_INVALID_TRANSITION,
                unit_text::finding_never_changes(part_flag, &address, &never_act(part_flag)),
            );
        }
        let parts: Vec<&[u8]> = FINDING_PARTS.to_vec();
        let spec = match parse_update(&aj, function, act, &parts) {
            Ok(s) => s,
            Err(d) => return d,
        };
        if closed && !spec.reason.wrong() {
            return refuse_text(
                function,
                ERR_INVALID_TRANSITION,
                unit_text::update_closed(act, &unit),
            );
        }
        match spec.part {
            b"statement" | b"reason" | b"ruled_out" | b"details" | b"withdrawn_why" => {
                let old = rec.value(spec.part);
                let new_val = match apply_text_form(&old, &spec, function, act, &address, &address)
                {
                    Ok(v) => v,
                    Err(d) => return d,
                };
                actions.push(Action::Set(spec.part.to_vec(), new_val));
            }
            b"settled_in" => {
                let UpdateForm::Set(v) = spec.form else {
                    return refuse_text(
                        function,
                        ERR_INVALID_ARGUMENT,
                        unit_text::update_set_only(act, spec.part),
                    );
                };
                let action = if v == b"none" {
                    Action::Unset(b"settled_in".to_vec())
                } else {
                    let Some((_, addr)) = resolve_one_scope(&ctx, &unit, v) else {
                        return refuse_text(
                            function,
                            ERR_ENTITY_NOT_FOUND,
                            scope_part_of_missing(act, v, &unit),
                        );
                    };
                    Action::Set(b"settled_in".to_vec(), addr)
                };
                actions.push(action);
            }
            b"digests" => {
                let UpdateForm::Set(v) = spec.form else {
                    return refuse_text(
                        function,
                        ERR_INVALID_ARGUMENT,
                        unit_text::update_set_only(act, spec.part),
                    );
                };
                let items: Vec<Vec<u8>> = if v == b"none" {
                    Vec::new()
                } else {
                    split_csv(v)
                };
                let mut targets: Vec<DigestTarget> = Vec::new();
                let mut addrs: Vec<Vec<u8>> = Vec::new();
                for item in &items {
                    let Some(target) = (match resolve_digest(data, &unit, item, function, act) {
                        Ok(t) => t,
                        Err(d) => return d,
                    }) else {
                        return refuse_text(
                            function,
                            ERR_ENTITY_NOT_FOUND,
                            unit_text::refs_missing(act, item),
                        );
                    };
                    addrs.push(target.address.clone());
                    targets.push(target);
                }
                actions.push(Action::Unset(b"digests".to_vec()));
                for a in &addrs {
                    actions.push(Action::Add(b"digests".to_vec(), a.clone()));
                }
                digest_targets = Some(targets);
            }
            b"refs" => {
                let current = final_refs
                    .clone()
                    .unwrap_or_else(|| builtin_refs(&rec, &finding_decl));
                let new_refs = match refs_value(
                    &current,
                    &spec,
                    data,
                    function,
                    act,
                    unit_text::NEXT_SET_DROP_IT,
                    &address,
                ) {
                    Ok(r) => r,
                    Err(d) => return d,
                };
                final_refs = Some(new_refs);
            }
            _ => {
                return refuse_text(
                    function,
                    ERR_INVALID_ARGUMENT,
                    unit_text::update_unknown_part(act, spec.part),
                );
            }
        }
        changes.push((
            spec.reason.change(),
            spec.reason.why().to_vec(),
            spec.part.to_vec(),
        ));
    }
    let stamp = match resolve_stamp(base, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let (how, why, _) = crate::unit_records::scope::join_choice(&changes);
    let part_label = crate::unit_records::scope::join_part_label(&changes);
    let refs = final_refs.unwrap_or_else(|| builtin_refs(&rec, &finding_decl));
    let b = PlanBase {
        function,
        module: b"unit",
        decl: &finding_decl,
        record_name: &key,
        old: Some(&bytes),
        unit: &unit,
        scope: Some(&key),
        now,
        today,
        caller: &base.caller,
    };
    let mut plans = match plan_fields(
        data,
        &b,
        &actions,
        refs,
        Some(how),
        Some(why.as_slice()),
        Some(part_label.as_slice()),
    ) {
        Ok(p) => vec![p],
        Err(d) => return d,
    };
    if let Some(new_targets) = digest_targets {
        let old_addrs = rec.values(b"digests");
        let old_targets: Vec<DigestTarget> = old_addrs
            .iter()
            .filter_map(|a| resolve_digest_quiet(data, &unit, a))
            .collect();
        let old_keys: Vec<Vec<u8>> = old_targets.iter().map(|t| t.key.clone()).collect();
        let new_keys: Vec<Vec<u8>> = new_targets.iter().map(|t| t.key.clone()).collect();
        for target in &new_targets {
            if old_keys.contains(&target.key) {
                continue;
            }
            if target.rec.value(b"status") != b"in_front" {
                continue;
            }
            let decl = match need_decl(
                data,
                b"unit",
                if target.is_entry {
                    &[b"unit", b"entry"]
                } else {
                    &[b"unit", b"note"]
                },
                function,
                act,
            ) {
                Ok(d) => d,
                Err(d) => return d,
            };
            let trefs = builtin_refs(&target.rec, &decl);
            let left = unit_text::digested_by_finding(&name);
            let ractions = vec![
                Action::Set(b"status".to_vec(), b"digested".to_vec()),
                Action::Set(b"left_why".to_vec(), left),
            ];
            let tb = PlanBase {
                function,
                module: b"unit",
                decl: &decl,
                record_name: &target.key,
                old: Some(&target.bytes),
                unit: &unit,
                scope: Some(&target.key),
                now,
                today,
                caller: &base.caller,
            };
            match plan_fields(data, &tb, &ractions, trefs, None, None, None) {
                Ok(p) => plans.push(p),
                Err(d) => return d,
            }
        }
        for target in &old_targets {
            if new_keys.contains(&target.key) {
                continue;
            }
            let expected_left = unit_text::digested_by_finding(&name);
            if target.rec.value(b"status") != b"digested"
                || target.rec.value(b"left_why") != expected_left
            {
                continue;
            }
            let decl = match need_decl(
                data,
                b"unit",
                if target.is_entry {
                    &[b"unit", b"entry"]
                } else {
                    &[b"unit", b"note"]
                },
                function,
                act,
            ) {
                Ok(d) => d,
                Err(d) => return d,
            };
            let trefs = builtin_refs(&target.rec, &decl);
            let ractions = vec![
                Action::Set(b"status".to_vec(), b"in_front".to_vec()),
                Action::Unset(b"left_why".to_vec()),
            ];
            let tb = PlanBase {
                function,
                module: b"unit",
                decl: &decl,
                record_name: &target.key,
                old: Some(&target.bytes),
                unit: &unit,
                scope: Some(&target.key),
                now,
                today,
                caller: &base.caller,
            };
            match plan_fields(data, &tb, &ractions, trefs, None, None, None) {
                Ok(p) => plans.push(p),
                Err(d) => return d,
            }
        }
    }
    match crate::unit_records::scope::stamp_plan(
        data,
        &ctx,
        &stamp,
        function,
        now,
        today,
        &base.caller,
    ) {
        Ok(Some(p)) => plans.push(p),
        Ok(None) => {}
        Err(d) => return d,
    }
    done(plans, Vec::new())
}

/// Answer a joined finding update after its landing: each act's answer from the record before
/// and after the joined write, the joined tail line, and the next gate once when stamped.
pub fn answer_finding_update_join(
    j: &JoinedRecordJob,
    data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let base = &j.job;
    let function = Function::RecordFindingUpdate;
    let act: &[u8] = unit_text::ACT_FINDING_UPDATE;
    let unit = record_unit_op(base, function, act).ok()?;
    let given = base.operand(1)?.to_vec();
    let name = stored_finding_name(&given)?;
    let key = record_name(&[&unit, b"finding", &name]);
    let old_bytes = value_of(data, &key)?;
    let old_rec = crate::store_text::parse(&old_bytes).ok()?;
    let new_bytes = plan
        .put(&crate::contract::Key::new(key.clone()))
        .map(<[u8]>::to_vec)
        .unwrap_or_else(|| old_bytes.clone());
    let new_rec = crate::store_text::parse(&new_bytes).ok()?;
    let declared = need_decl(data, b"unit", &[b"unit", b"finding"], function, act).ok()?;
    let address = finding_address(&unit, &name);
    let refs = referrers(data, &address);
    let shown_given = given_when_differs(&name, &given);
    let unchanged = plan.put(&crate::contract::Key::new(key.clone())).is_none();
    let mut out = Vec::new();
    for a in &j.acts {
        let aj = joined_act_job(base, a.flags.clone());
        let parts: Vec<&[u8]> = FINDING_PARTS.to_vec();
        let spec = parse_update(&aj, function, act, &parts).ok()?;
        let (before, after) = match spec.part {
            b"refs" => (
                display_list(&builtin_refs(&old_rec, &declared)),
                display_list(&builtin_refs(&new_rec, &declared)),
            ),
            b"digests" => (
                display_list(&old_rec.values(b"digests")),
                display_list(&new_rec.values(b"digests")),
            ),
            _ => (
                line_or_none(&old_rec, spec.part),
                line_or_none(&new_rec, spec.part),
            ),
        };
        let answer = if unchanged {
            unit_text::finding_update_answer_unchanged(
                &address,
                spec.part,
                &before,
                &after,
                &refs,
                None,
                shown_given,
            )
        } else if spec.reason.not_said() {
            unit_text::finding_update_answer_not_said(
                &address,
                spec.part,
                &before,
                &after,
                &refs,
                None,
                shown_given,
            )
        } else {
            unit_text::finding_update_answer(
                &address,
                spec.part,
                spec.reason.wrong(),
                spec.reason.why(),
                &before,
                &after,
                &refs,
                None,
                None,
                shown_given,
            )
        };
        out.extend_from_slice(&answer);
    }
    if !unchanged && j.acts.len() >= 2 {
        out.extend_from_slice(&unit_text::acts_landed(j.acts.len()));
    }
    if let Some(g) =
        crate::unit_records::scope::stamp_gate(base, data, Function::RecordFindingUpdate, act)
            .ok()?
    {
        out.extend_from_slice(&g);
    }
    Some(record_answer(function, out, Vec::new()))
}

/// Answer `ctx unit finding update` after its landing.
pub fn answer_finding_update(
    job: &RecordJob,
    data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let function = Function::RecordFindingUpdate;
    let act: &[u8] = unit_text::ACT_FINDING_UPDATE;
    let unit = record_unit_op(job, function, act).ok()?;
    let given = job.operand(1)?.to_vec();
    let name = stored_finding_name(&given)?;
    let key = record_name(&[&unit, b"finding", &name]);
    let old_bytes = value_of(data, &key)?;
    let old_rec = crate::store_text::parse(&old_bytes).ok()?;
    let new_bytes = plan
        .put(&crate::contract::Key::new(key.clone()))
        .map(<[u8]>::to_vec)
        .unwrap_or_else(|| old_bytes.clone());
    let new_rec = crate::store_text::parse(&new_bytes).ok()?;
    let declared = need_decl(data, b"unit", &[b"unit", b"finding"], function, act).ok()?;
    let address = finding_address(&unit, &name);
    let refs = referrers(data, &address);
    let shown_given = given_when_differs(&name, &given);
    let gate =
        crate::unit_records::scope::stamp_gate(job, data, Function::RecordFindingUpdate, act)
            .ok()?;
    let new_flags = has_new_flag(job);
    let old_flags = has_old_flag(job);
    let unchanged = plan.put(&crate::contract::Key::new(key.clone())).is_none();
    if old_flags && !new_flags {
        let summary = job.flag(b"summary").filter(|v| !v.is_empty());
        let part: &[u8] = if summary.is_some() {
            b"statement"
        } else {
            b"refs"
        };
        let (before, after) = if part == b"statement" {
            (
                line_or_none(&old_rec, b"statement"),
                line_or_none(&new_rec, b"statement"),
            )
        } else {
            (
                display_list(&builtin_refs(&old_rec, &declared)),
                display_list(&builtin_refs(&new_rec, &declared)),
            )
        };
        let out = if unchanged {
            unit_text::finding_update_answer_unchanged(
                &address,
                part,
                &before,
                &after,
                &refs,
                gate.as_deref(),
                shown_given,
            )
        } else {
            unit_text::finding_update_answer_not_said(
                &address,
                part,
                &before,
                &after,
                &refs,
                gate.as_deref(),
                shown_given,
            )
        };
        return Some(record_answer(function, out, Vec::new()));
    }
    let parts: Vec<&[u8]> = FINDING_PARTS.to_vec();
    let spec = parse_update(job, function, act, &parts).ok()?;
    let (before, after) = match spec.part {
        b"refs" => (
            display_list(&builtin_refs(&old_rec, &declared)),
            display_list(&builtin_refs(&new_rec, &declared)),
        ),
        b"digests" => (
            display_list(&old_rec.values(b"digests")),
            display_list(&new_rec.values(b"digests")),
        ),
        _ => (
            line_or_none(&old_rec, spec.part),
            line_or_none(&new_rec, spec.part),
        ),
    };
    let out = if unchanged {
        unit_text::finding_update_answer_unchanged(
            &address,
            spec.part,
            &before,
            &after,
            &refs,
            gate.as_deref(),
            shown_given,
        )
    } else if spec.reason.not_said() {
        unit_text::finding_update_answer_not_said(
            &address,
            spec.part,
            &before,
            &after,
            &refs,
            gate.as_deref(),
            shown_given,
        )
    } else {
        unit_text::finding_update_answer(
            &address,
            spec.part,
            spec.reason.wrong(),
            spec.reason.why(),
            &before,
            &after,
            &refs,
            None,
            gate.as_deref(),
            shown_given,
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
