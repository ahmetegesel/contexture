//! Family three: the note's add, let-go, and update. Pure decisions over the job and data; answers
//! read the pre-landing data and the plan's landing bytes.

use crate::contract::{
    Answer, Data, Decision, Function, HookTell, Landing, Plan, ERR_ENTITY_NOT_FOUND,
    ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION,
};
use crate::job::RecordJob;
use crate::record_write::plan::RecordPlan;
use crate::store_text::{Action, Record};
use crate::unit_records::stamp::resolve_stamp;
use crate::unit_records::update::{UpdateForm, UpdateReason, UpdateSpec};
use crate::unit_records::{
    builtin_refs, check_address_ref, display_scopes, need_decl, need_unit_ctx, need_value,
    note_address, parsed, plan_fields, record_answer, record_name, record_unit_op, referrers,
    referrers_ensure, refuse_text, resolve_scopes, scope_part_of_missing, scopes_from_data,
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
            out.push(unit_address_scope(unit, &s.name));
        } else if let Some(rest) = v.strip_prefix(&scope_addr_prefix(unit)[..]) {
            if scopes.iter().any(|s| s.name == rest) {
                out.push(unit_address_scope(unit, rest));
            } else {
                return Err(v.to_vec());
            }
        } else {
            return Err(v.to_vec());
        }
    }
    Ok(out)
}

fn scope_addr_prefix(unit: &[u8]) -> Vec<u8> {
    let mut out = b"unit#".to_vec();
    out.extend_from_slice(unit);
    out.extend_from_slice(b"/scope/");
    out
}

fn unit_address_scope(unit: &[u8], scope: &[u8]) -> Vec<u8> {
    let mut out = scope_addr_prefix(unit);
    out.extend_from_slice(scope);
    out
}

fn labels(addrs: &[Vec<u8>]) -> Vec<Vec<u8>> {
    display_scopes(addrs)
}

// ---------------------------------------------------------------- add

/// Decide `ctx unit note add`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_note_add(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordNoteAdd;
    let act: &[u8] = unit_text::ACT_NOTE_ADD;
    let unit = match record_unit_op(job, function, act) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let Some(text) = job.flag(b"what").filter(|v| !v.is_empty()) else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::note_add_no_what(),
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
    let note_decl = match need_decl(data, b"unit", &[b"unit", b"note"], function, act) {
        Ok(d) => d,
        Err(d) => return d,
    };
    let about_named = job.has_flag(b"about");
    let mut about: Vec<Vec<u8>> = if about_named {
        let raw = job.flag(b"about").unwrap_or(b"none");
        match resolve_scopes(&ctx, &unit, raw) {
            Ok(v) => v,
            Err(item) => {
                return refuse_text(
                    function,
                    ERR_ENTITY_NOT_FOUND,
                    unit_text::about_missing(act, &item, &unit),
                )
            }
        }
    } else {
        Vec::new()
    };
    // puts-right: the old note in the same unit, marked put_right in the same write.
    let mut puts_right_key: Option<Vec<u8>> = None;
    let mut puts_right_old: Option<(Vec<u8>, Vec<u8>, Record)> = None;
    let mut puts_right_id: Option<Vec<u8>> = None;
    if let Some(raw) = job.flag(b"puts-right") {
        let (key, id) = match resolve_note_operand(data, &unit, raw, function, act) {
            Ok(Some(v)) => v,
            Ok(None) => {
                return refuse_text(
                    function,
                    ERR_ENTITY_NOT_FOUND,
                    unit_text::note_add_puts_right_missing(raw, &unit),
                )
            }
            Err(d) => return d,
        };
        let Some(bytes) = (match need_value(data, &key, function) {
            Ok(v) => v,
            Err(d) => return d,
        }) else {
            return refuse_text(
                function,
                ERR_ENTITY_NOT_FOUND,
                unit_text::note_add_puts_right_missing(raw, &unit),
            );
        };
        let rec = match parsed(&bytes, function, act) {
            Ok(r) => r,
            Err(d) => return d,
        };
        if !about_named {
            about = rec.values(b"about");
        }
        puts_right_key = Some(key);
        puts_right_id = Some(id);
        puts_right_old = Some((raw.to_vec(), bytes, rec));
    }
    let mut refs = Vec::new();
    for r in job.flag_values(b"ref") {
        if r.is_empty() {
            continue;
        }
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
    let (id, note_key) =
        match crate::unit_records::mint_generated(data, &unit, b"note", b'n', function, act) {
            Ok(v) => v,
            Err(d) => return d,
        };
    let mut actions = vec![
        Action::Set(b"text".to_vec(), text.to_vec()),
        Action::Set(b"status".to_vec(), b"in_front".to_vec()),
    ];
    if let Some(said) = job.flag(b"said-by").filter(|v| !v.is_empty()) {
        actions.push(Action::Set(b"said_by".to_vec(), said.to_vec()));
    }
    for a in &about {
        actions.push(Action::Add(b"about".to_vec(), a.clone()));
    }
    if let Some(old) = puts_right_old.as_ref() {
        let addr = note_address(&unit, &puts_right_id.clone().unwrap_or_default());
        actions.push(Action::Set(b"puts_right".to_vec(), addr));
        let _ = old;
    }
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
    let mut plans = Vec::new();
    match plan_fields(data, &nb, &actions, refs, None, None, None) {
        Ok(p) => plans.push(p),
        Err(d) => return d,
    }
    // The old note leaves the front marked put right in the same write.
    if let (Some(old_key), Some((_, old_bytes, old_rec))) = (puts_right_key, puts_right_old) {
        let old_refs = builtin_refs(&old_rec, &note_decl);
        let left = unit_text::put_right_left(&id);
        let old_actions = vec![
            Action::Set(b"status".to_vec(), b"put_right".to_vec()),
            Action::Set(b"left_why".to_vec(), left),
        ];
        let ob = PlanBase {
            function,
            module: b"unit",
            decl: &note_decl,
            record_name: &old_key,
            old: Some(&old_bytes),
            unit: &unit,
            scope: Some(&old_key),
            now,
            today,
            caller: &job.caller,
        };
        match plan_fields(data, &ob, &old_actions, old_refs, None, None, None) {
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

/// Answer `ctx unit note add` after its landing.
pub fn answer_note_add(
    job: &RecordJob,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = record_unit_op(job, Function::RecordNoteAdd, unit_text::ACT_NOTE_ADD).ok()?;
    let scopes = scopes_from_data(data, &unit);
    let about_named = job.has_flag(b"about");
    let mut about: Vec<Vec<u8>> = if about_named {
        let raw = job.flag(b"about").unwrap_or(b"none");
        resolve_about(&scopes, &unit, raw).ok()?
    } else {
        Vec::new()
    };
    let mut puts_right_id: Option<Vec<u8>> = None;
    if let Some(raw) = job.flag(b"puts-right") {
        let (_, id) = resolve_note_operand(
            data,
            &unit,
            raw,
            Function::RecordNoteAdd,
            unit_text::ACT_NOTE_ADD,
        )
        .ok()??;
        if !about_named {
            let key = record_name(&[&unit, b"note", &id]);
            let bytes = value_of(data, &key)?;
            let rec = crate::store_text::parse(&bytes).ok()?;
            about = rec.values(b"about");
        }
        puts_right_id = Some(id);
    }
    let waiting: Vec<Vec<u8>> = about
        .iter()
        .filter_map(|a| {
            scopes
                .iter()
                .find(|s| crate::unit_records::scope_address(&unit, &s.name) == *a || s.name == *a)
                .filter(|s| s.rec.value(b"status") == b"waiting")
                .map(|s| s.name.clone())
        })
        .collect();
    let prefix = record_name(&[&unit, b"note", b""]);
    let keys = prefix_keys_of(data, &prefix);
    let n = crate::unit_records::max_generated(&keys, b'n');
    let mut id = b"n".to_vec();
    id.extend_from_slice(n.to_string().as_bytes());
    let gate = crate::unit_records::scope::stamp_gate(
        job,
        data,
        Function::RecordNoteAdd,
        unit_text::ACT_NOTE_ADD,
    )
    .ok()?;
    let out = unit_text::note_add_answer(
        &id,
        &labels(&about),
        &waiting,
        puts_right_id.as_deref(),
        gate.as_deref(),
    );
    Some(record_answer(Function::RecordNoteAdd, out, Vec::new()))
}

// ---------------------------------------------------------------- let go

pub(crate) struct Target {
    pub is_entry: bool,
    pub label: Vec<u8>,
    pub key: Vec<u8>,
    pub bytes: Vec<u8>,
    pub rec: Record,
}

type NoteOperand = Option<(Vec<u8>, Vec<u8>)>;

fn resolve_note_operand(
    data: &Data,
    unit: &[u8],
    raw: &[u8],
    function: Function,
    act: &[u8],
) -> Result<NoteOperand, Decision> {
    let id: Vec<u8> = if let Some(rest) = raw.strip_prefix(b"unit#") {
        let Some(pos) = rest.iter().position(|&c| c == b'/') else {
            return Ok(None);
        };
        let owner = &rest[..pos];
        let tail = &rest[pos + 1..];
        if owner != unit {
            return Ok(None);
        }
        let Some(note) = tail.strip_prefix(b"note/") else {
            return Ok(None);
        };
        if note.is_empty() || note.contains(&b'/') {
            return Ok(None);
        }
        note.to_vec()
    } else {
        if raw.is_empty() || raw.contains(&b'/') {
            return Ok(None);
        }
        raw.to_vec()
    };
    let key = record_name(&[unit, b"note", &id]);
    match need_value(data, &key, function)? {
        Some(_) => Ok(Some((key, id))),
        None => {
            let _ = (function, act);
            Ok(None)
        }
    }
}

fn resolve_target(
    data: &Data,
    unit: &[u8],
    raw: &[u8],
    function: Function,
    act: &[u8],
) -> Result<Option<Target>, Decision> {
    let mut note_id: Option<Vec<u8>> = None;
    let mut entry_slug: Option<Vec<u8>> = None;
    if let Some(rest) = raw.strip_prefix(b"unit#") {
        let Some(pos) = rest.iter().position(|&c| c == b'/') else {
            return Ok(None);
        };
        let owner = &rest[..pos];
        let tail = &rest[pos + 1..];
        if owner != unit {
            return Ok(None);
        }
        if let Some(id) = tail.strip_prefix(b"note/") {
            if id.is_empty() || id.contains(&b'/') {
                return Ok(None);
            }
            note_id = Some(id.to_vec());
        } else if let Some(slug) = tail.strip_prefix(b"entry/") {
            if slug.is_empty() || slug.contains(&b'/') {
                return Ok(None);
            }
            entry_slug = Some(slug.to_vec());
        } else {
            return Ok(None);
        }
    } else {
        if raw.is_empty() || raw.contains(&b'/') {
            return Ok(None);
        }
        note_id = Some(raw.to_vec());
    }
    if let Some(id) = note_id {
        let key = record_name(&[unit, b"note", &id]);
        if let Some(bytes) = need_value(data, &key, function)? {
            let rec = parsed(&bytes, function, act)?;
            return Ok(Some(Target {
                is_entry: false,
                label: id,
                key,
                bytes,
                rec,
            }));
        }
        if entry_slug.is_none() && !raw.starts_with(b"unit#") {
            let key = record_name(&[unit, b"entry", &id]);
            if let Some(bytes) = need_value(data, &key, function)? {
                let rec = parsed(&bytes, function, act)?;
                return Ok(Some(Target {
                    is_entry: true,
                    label: id,
                    key,
                    bytes,
                    rec,
                }));
            }
        }
        return Ok(None);
    }
    if let Some(slug) = entry_slug {
        let key = record_name(&[unit, b"entry", &slug]);
        if let Some(bytes) = need_value(data, &key, function)? {
            let rec = parsed(&bytes, function, act)?;
            return Ok(Some(Target {
                is_entry: true,
                label: slug,
                key,
                bytes,
                rec,
            }));
        }
    }
    Ok(None)
}

/// Decide `ctx unit note let-go`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_note_let_go(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordNoteLetGo;
    let act: &[u8] = unit_text::ACT_NOTE_LET_GO;
    let unit = match record_unit_op(job, function, act) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let Some(why) = job.flag(b"why").filter(|v| !v.is_empty()) else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::note_let_go_reason(),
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
    let raw = job.operand(1).unwrap_or(b"");
    let Some(target) = (match resolve_target(data, &unit, raw, function, act) {
        Ok(t) => t,
        Err(d) => return d,
    }) else {
        return refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            unit_text::note_let_go_missing(raw),
        );
    };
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
    let refs = builtin_refs(&target.rec, &decl);
    let left = unit_text::let_go_left(why);
    let actions = vec![
        Action::Set(
            b"status".to_vec(),
            if target.is_entry {
                b"left".to_vec()
            } else {
                b"let_go".to_vec()
            },
        ),
        Action::Set(b"left_why".to_vec(), left),
    ];
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let now = job.now.as_slice();
    let today = job.today.as_slice();
    let b = PlanBase {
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
    let mut plans = Vec::new();
    match plan_fields(data, &b, &actions, refs, None, Some(why), None) {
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

/// Answer `ctx unit note let-go` after its landing.
pub fn answer_note_let_go(
    job: &RecordJob,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = record_unit_op(job, Function::RecordNoteLetGo, unit_text::ACT_NOTE_LET_GO).ok()?;
    let why = job.flag(b"why")?;
    let raw = job.operand(1)?;
    let target = resolve_target(
        data,
        &unit,
        raw,
        Function::RecordNoteLetGo,
        unit_text::ACT_NOTE_LET_GO,
    )
    .ok()??;
    let gate = crate::unit_records::scope::stamp_gate(
        job,
        data,
        Function::RecordNoteLetGo,
        unit_text::ACT_NOTE_LET_GO,
    )
    .ok()?;
    let out = unit_text::note_let_go_answer(target.is_entry, &target.label, why, gate.as_deref());
    Some(record_answer(Function::RecordNoteLetGo, out, Vec::new()))
}

// ---------------------------------------------------------------- update

fn parse_note_update<'a>(
    job: &'a RecordJob,
    function: Function,
) -> Result<UpdateSpec<'a>, Decision> {
    let Some(part) = job.flag(b"part").filter(|p| !p.is_empty()) else {
        return Err(refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::note_update_no_part(),
        ));
    };
    if part != b"about" {
        return Err(refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::note_update_unknown_part(part),
        ));
    }
    let has_replace = job.has_flag(b"replace") || job.has_flag(b"with");
    let has_add = job.has_flag(b"add");
    let forms = usize::from(has_replace) + usize::from(has_add) + usize::from(job.has_flag(b"set"));
    if (has_replace || has_add) && forms == 1 {
        return Err(refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::note_update_set_only(),
        ));
    }
    if forms != 1 {
        return Err(refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::note_update_one_form(),
        ));
    }
    let Some(value) = job.flag(b"set").filter(|v| !v.is_empty()) else {
        return Err(refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::note_update_empty_value(),
        ));
    };
    let reason = match (job.flag(b"changed"), job.flag(b"wrong")) {
        (Some(c), None) if !c.is_empty() => UpdateReason::Changed(c),
        (None, Some(w)) if !w.is_empty() => UpdateReason::Wrong(w),
        _ => {
            return Err(refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::note_update_reason(),
            ))
        }
    };
    Ok(UpdateSpec {
        part: b"about",
        line: None,
        form: UpdateForm::Set(value),
        reason,
    })
}

/// Decide `ctx unit note update`.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub fn decide_note_update(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordNoteUpdate;
    let act: &[u8] = unit_text::ACT_NOTE_UPDATE;
    let unit = match record_unit_op(job, function, act) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let raw = job.operand(1).unwrap_or(b"");
    // A note's text never changes: a text part refuses naming the puts-right act.
    if job.flag(b"part") == Some(b"text".as_slice()) {
        let (_, id) = match resolve_note_operand(data, &unit, raw, function, act) {
            Ok(Some(v)) => v,
            Ok(None) => {
                return refuse_text(
                    function,
                    ERR_ENTITY_NOT_FOUND,
                    unit_text::note_update_missing(raw, &unit),
                )
            }
            Err(d) => return d,
        };
        return refuse_text(
            function,
            ERR_INVALID_TRANSITION,
            unit_text::note_text_never(&id),
        );
    }
    let ctx = match need_unit_ctx(data, &unit, function, act) {
        Ok(c) => c,
        Err(d) => return d,
    };
    let Some((key, id)) = (match resolve_note_operand(data, &unit, raw, function, act) {
        Ok(v) => v,
        Err(d) => return d,
    }) else {
        return refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            unit_text::note_update_missing(raw, &unit),
        );
    };
    let spec = match parse_note_update(job, function) {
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
    let Some(bytes) = (match need_value(data, &key, function) {
        Ok(v) => v,
        Err(d) => return d,
    }) else {
        return refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            unit_text::note_update_missing(raw, &unit),
        );
    };
    let rec = match parsed(&bytes, function, act) {
        Ok(r) => r,
        Err(d) => return d,
    };
    let note_decl = match need_decl(data, b"unit", &[b"unit", b"note"], function, act) {
        Ok(d) => d,
        Err(d) => return d,
    };
    if let Err(d) = referrers_ensure(data, function, act) {
        return d;
    }
    let stamp = match resolve_stamp(job, data, function, act) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let UpdateForm::Set(raw_about) = spec.form else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::update_one_form(act),
        );
    };
    let about = match resolve_scopes(&ctx, &unit, raw_about) {
        Ok(v) => v,
        Err(item) => {
            return refuse_text(
                function,
                ERR_ENTITY_NOT_FOUND,
                scope_part_of_missing(act, &item, &unit),
            )
        }
    };
    let mut actions = vec![Action::Unset(b"about".to_vec())];
    for a in &about {
        actions.push(Action::Add(b"about".to_vec(), a.clone()));
    }
    let refs = builtin_refs(&rec, &note_decl);
    let now = job.now.as_slice();
    let today = job.today.as_slice();
    let b = PlanBase {
        function,
        module: b"unit",
        decl: &note_decl,
        record_name: &key,
        old: Some(&bytes),
        unit: &unit,
        scope: Some(&key),
        now,
        today,
        caller: &job.caller,
    };
    let mut plans = Vec::new();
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
    let _ = id;
    done(plans, Vec::new())
}

/// Answer `ctx unit note update` after its landing.
pub fn answer_note_update(
    job: &RecordJob,
    data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let function = Function::RecordNoteUpdate;
    let act: &[u8] = unit_text::ACT_NOTE_UPDATE;
    let unit = record_unit_op(job, function, act).ok()?;
    let raw = job.operand(1)?;
    let (key, id) = resolve_note_operand(data, &unit, raw, function, act).ok()??;
    let spec = parse_note_update(job, function).ok()?;
    let old_bytes = value_of(data, &key)?;
    let old_rec = crate::store_text::parse(&old_bytes).ok()?;
    let new_bytes = plan
        .put(&crate::contract::Key::new(key.clone()))
        .map(<[u8]>::to_vec)
        .unwrap_or_else(|| old_bytes.clone());
    let new_rec = crate::store_text::parse(&new_bytes).ok()?;
    let about_display = |rec: &Record| {
        let l = labels(&rec.values(b"about"));
        if l.is_empty() {
            unit_text::no_scope_label()
        } else {
            unit_text::join_labels(&l)
        }
    };
    let before = about_display(&old_rec);
    let after = about_display(&new_rec);
    let address = note_address(&unit, &id);
    let refs = referrers(data, &address);
    let gate =
        crate::unit_records::scope::stamp_gate(job, data, Function::RecordNoteUpdate, act).ok()?;
    let unchanged = plan.put(&crate::contract::Key::new(key.clone())).is_none();
    let out = if unchanged {
        unit_text::update_answer_unchanged(
            &address,
            b"about",
            &before,
            &after,
            &refs,
            false,
            gate.as_deref(),
        )
    } else {
        unit_text::note_update_answer(
            &address,
            &id,
            &labels(&new_rec.values(b"about")),
            spec.reason.wrong(),
            spec.reason.why(),
            &before,
            &after,
            &refs,
            gate.as_deref(),
        )
    };
    Some(record_answer(function, out, Vec::new()))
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
