//! Shared helpers of the quiet aliases of today's verbs over the step-five record commands: the
//! internal not_said marker the pure core reads, the record-job builder from mapped operands and
//! flags, the sequential `+` joined act runner, the small record-read bridges (a scope's status,
//! the core load's JSON arrays and tagged text lines), and the refused line printer.

use ctx_core::contract::Notice;
use ctx_core::job::{Job, RecordFlag, RecordJob};
use ctx_loop::store::Store;
use ctx_record::refusal::{self, Form};

use crate::stream::Output;

use super::records_wire::{self, Parsed, Run};
use super::wire::cat;

/// The internal flag name carrying the alias rule's not_said fact to the core decision.
pub const NOT_SAID_FLAG: &[u8] = ctx_core::unit_records::ALIAS_NOT_SAID_FLAG;

/// One value flag as the core's `RecordJob` holds it.
pub fn value_flag(name: &[u8], value: &[u8]) -> RecordFlag {
    RecordFlag {
        name: name.to_vec(),
        value: Some(value.to_vec()),
    }
}

/// One word flag as the core's `RecordJob` holds it.
pub fn word_flag(name: &[u8]) -> RecordFlag {
    RecordFlag {
        name: name.to_vec(),
        value: None,
    }
}

/// The alias marker flag: a fact the new act requires and the old verb never took is recorded
/// not_said by the core decision.
pub fn not_said_flag() -> RecordFlag {
    word_flag(NOT_SAID_FLAG)
}

/// Build one record job from mapped operands and flags with the command's clock reading.
pub fn job(
    inputs: &crate::inputs::Inputs,
    operands: Vec<Vec<u8>>,
    flags: Vec<RecordFlag>,
    json: bool,
) -> RecordJob {
    records_wire::job(inputs, Parsed { operands, flags }, None, json)
}

/// Run one job through the shared loop and print its answer, hooks, or refusal.
pub fn run(inputs: &crate::inputs::Inputs, job: &Job, sink: &mut Output) -> i32 {
    let hit = records_wire::run(inputs, job);
    records_wire::finish(hit, inputs, sink)
}

/// Run one command's acts joined by `+` in order: each act is one record job; the run stops at
/// the first refusal or failure. A single job prints exactly as one record command.
pub fn run_jobs(inputs: &crate::inputs::Inputs, jobs: &[Job], sink: &mut Output) -> i32 {
    let mut rc = 0;
    for job in jobs {
        rc = run(inputs, job, sink);
        if rc != 0 {
            return rc;
        }
    }
    rc
}

/// Run one job and, when the core answers it, print the alias's today JSON body instead of the
/// command's text answer.
pub fn run_json<F: FnOnce() -> Vec<u8>>(
    inputs: &crate::inputs::Inputs,
    job: &Job,
    render: F,
    sink: &mut Output,
) -> i32 {
    let hit = records_wire::run(inputs, job);
    let body = match &hit {
        Run::Answered { .. } => Some(render()),
        _ => None,
    };
    records_wire::finish_with(hit, inputs, sink, body, false)
}

/// Run one joined job, printing the joined refusal form on a refusal.
pub fn run_joined(inputs: &crate::inputs::Inputs, job: &Job, sink: &mut Output) -> i32 {
    let hit = records_wire::run(inputs, job);
    records_wire::finish_with(hit, inputs, sink, None, true)
}

/// Run one joined job with the alias's today JSON body replacing the text answer.
pub fn run_joined_json<F: FnOnce() -> Vec<u8>>(
    inputs: &crate::inputs::Inputs,
    job: &Job,
    render: F,
    sink: &mut Output,
) -> i32 {
    let hit = records_wire::run(inputs, job);
    let body = match &hit {
        Run::Answered { .. } => Some(render()),
        _ => None,
    };
    records_wire::finish_with(hit, inputs, sink, body, true)
}

/// Read one unit record's parsed stored bytes after a landing.
pub fn read_record(
    inputs: &crate::inputs::Inputs,
    key: &[u8],
) -> Option<ctx_core::store_text::Record> {
    let store = Store::open(&inputs.opened, &inputs.edge, b"unit");
    let bytes = store.record_get(key).ok().flatten()?;
    ctx_core::store_text::parse(&bytes).ok()
}

/// Whether one unit record exists at its key.
pub fn record_exists(inputs: &crate::inputs::Inputs, key: &[u8]) -> bool {
    let store = Store::open(&inputs.opened, &inputs.edge, b"unit");
    store.record_get(key).ok().flatten().is_some()
}

fn jstr_or_null(v: &[u8]) -> Vec<u8> {
    if v.is_empty() {
        b"null".to_vec()
    } else {
        ctx_core::text::jstr(v)
    }
}

fn jstr_list(items: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![b'['];
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push(b',');
        }
        out.extend_from_slice(&ctx_core::text::jstr(item));
    }
    out.push(b']');
    out
}

fn rec_refs(rec: &ctx_core::store_text::Record) -> Vec<Vec<u8>> {
    rec.field(b"ref")
        .map(|f| f.values.clone())
        .unwrap_or_default()
}

fn scope_status_legacy(status: &[u8]) -> Vec<u8> {
    match status {
        b"waiting" => b"TODO".to_vec(),
        b"in_hand" => b"IN_PROGRESS".to_vec(),
        b"concluded" => b"DONE".to_vec(),
        b"dropped" => b"DROPPED".to_vec(),
        other => other.to_vec(),
    }
}

/// Today's task object JSON built from a scope record: the item shape (slug, status, objective)
/// or the full shape with every field today's task answer carried.
pub fn task_object(rec: &ctx_core::store_text::Record, slug: &[u8], item: bool) -> Vec<u8> {
    let status = scope_status_legacy(&rec.value(b"status"));
    let mut out = b"{\"slug\":".to_vec();
    out.extend_from_slice(&ctx_core::text::jstr(slug));
    if !item {
        out.extend_from_slice(b",\"ordinal\":1");
    }
    out.extend_from_slice(b",\"status\":");
    out.extend_from_slice(&ctx_core::text::jstr(&status));
    out.extend_from_slice(b",\"objective\":");
    out.extend_from_slice(&ctx_core::text::jstr(&rec.value(b"objective")));
    if !item {
        out.extend_from_slice(b",\"refs\":");
        out.extend_from_slice(&jstr_list(&rec_refs(rec)));
        out.extend_from_slice(b",\"description\":");
        out.extend_from_slice(&jstr_or_null(&rec.value(b"description")));
        out.extend_from_slice(b",\"criteria\":");
        out.extend_from_slice(&jstr_or_null(&rec.value(b"criteria")));
        out.extend_from_slice(b",\"details\":");
        out.extend_from_slice(&jstr_or_null(&rec.value(b"details")));
        out.extend_from_slice(
            b",\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"next\":null",
        );
    }
    out.push(b'}');
    out
}

/// Today's task write answer JSON: `{"unit":...,"task":{...}}`.
pub fn task_answer_json(
    unit: &[u8],
    slug: &[u8],
    rec: &ctx_core::store_text::Record,
    item: bool,
) -> Vec<u8> {
    let mut out = b"{\"unit\":".to_vec();
    out.extend_from_slice(&ctx_core::text::jstr(unit));
    out.extend_from_slice(b",\"task\":");
    out.extend_from_slice(&task_object(rec, slug, item));
    out.push(b'}');
    out.push(b'\n');
    out
}

fn receipt_entry_json(slug: &[u8], what: &[u8], today: &[u8], word: &[u8]) -> Vec<u8> {
    let entry_slug = cat(&[today, b"-", slug, b"-", word]);
    let mut out = b"{\"kind\":\"entry\",\"slug\":".to_vec();
    out.extend_from_slice(&ctx_core::text::jstr(&entry_slug));
    out.extend_from_slice(b",\"occurrence\":1,\"seq\":1,\"anchor\":null,\"what\":");
    out.extend_from_slice(&jstr_or_null(what));
    out.extend_from_slice(
        b",\"group\":null,\"rhythm\":null,\"knowledge\":false,\"thread\":\"none\",\"legacy_status\":null,\"refs\":[],\"closers\":[],\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"next\":null}",
    );
    out
}

/// Today's task complete answer JSON: unit, the task item, and the receipt entry.
pub fn task_complete_json(
    unit: &[u8],
    slug: &[u8],
    rec: &ctx_core::store_text::Record,
    today: &[u8],
) -> Vec<u8> {
    let evidence = rec.value(b"outcome");
    let what = cat(&[b"backlog/", slug, b": DONE (", &evidence, b")"]);
    let mut out = b"{\"unit\":".to_vec();
    out.extend_from_slice(&ctx_core::text::jstr(unit));
    out.extend_from_slice(b",\"task\":");
    out.extend_from_slice(&task_object(rec, slug, true));
    out.extend_from_slice(b",\"receipt\":");
    out.extend_from_slice(&receipt_entry_json(slug, &what, today, b"completed"));
    out.push(b'}');
    out.push(b'\n');
    out
}

/// Today's task drop answer JSON: unit, the slug, and the receipt entry.
pub fn task_drop_json(
    unit: &[u8],
    slug: &[u8],
    rec: &ctx_core::store_text::Record,
    today: &[u8],
) -> Vec<u8> {
    let reason = rec.value(b"dropped_why");
    let what = cat(&[b"backlog/", slug, b": DROPPED (", &reason, b")"]);
    let mut out = b"{\"unit\":".to_vec();
    out.extend_from_slice(&ctx_core::text::jstr(unit));
    out.extend_from_slice(b",\"slug\":");
    out.extend_from_slice(&ctx_core::text::jstr(slug));
    out.extend_from_slice(b",\"receipt\":");
    out.extend_from_slice(&receipt_entry_json(slug, &what, today, b"dropped"));
    out.push(b'}');
    out.push(b'\n');
    out
}

/// Today's finding object JSON built from a finding record.
pub fn finding_object(rec: &ctx_core::store_text::Record, name: &[u8], given: &[u8]) -> Vec<u8> {
    let successor = rec.value(b"successor");
    let stands = rec.value(b"status") == b"stands";
    let mut out = b"{\"name\":".to_vec();
    out.extend_from_slice(&ctx_core::text::jstr(name));
    out.extend_from_slice(b",\"ordinal\":1,\"supersedes\":null,\"refs\":");
    out.extend_from_slice(&jstr_list(&rec_refs(rec)));
    out.extend_from_slice(b",\"summary\":");
    out.extend_from_slice(&ctx_core::text::jstr(&rec.value(b"statement")));
    out.extend_from_slice(
        b",\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"superseded_by\":",
    );
    out.extend_from_slice(&jstr_or_null(&successor));
    out.extend_from_slice(b",\"active\":");
    out.extend_from_slice(ctx_core::text::jbool(stands));
    out.extend_from_slice(b",\"next\":null");
    if given != name {
        out.extend_from_slice(b",\"given_as\":");
        out.extend_from_slice(&ctx_core::text::jstr(given));
    }
    out.push(b'}');
    out
}

/// Today's finding add/update answer JSON: `{"unit":...,"finding":{...}}`.
pub fn finding_answer_json(
    unit: &[u8],
    name: &[u8],
    given: &[u8],
    rec: &ctx_core::store_text::Record,
) -> Vec<u8> {
    let mut out = b"{\"unit\":".to_vec();
    out.extend_from_slice(&ctx_core::text::jstr(unit));
    out.extend_from_slice(b",\"finding\":");
    out.extend_from_slice(&finding_object(rec, name, given));
    out.push(b'}');
    out.push(b'\n');
    out
}

/// Today's finding supersede answer JSON: unit, the superseded name, and the new finding.
pub fn finding_supersede_json(
    unit: &[u8],
    old_name: &[u8],
    new_name: &[u8],
    new_given: &[u8],
    rec: &ctx_core::store_text::Record,
) -> Vec<u8> {
    let mut out = b"{\"unit\":".to_vec();
    out.extend_from_slice(&ctx_core::text::jstr(unit));
    out.extend_from_slice(b",\"superseded\":");
    out.extend_from_slice(&ctx_core::text::jstr(old_name));
    out.extend_from_slice(b",\"finding\":");
    out.extend_from_slice(&finding_object(rec, new_name, new_given));
    out.push(b'}');
    out.push(b'\n');
    out
}

/// Today's finding drop answer JSON: unit and the dropped finding's name.
pub fn finding_drop_json(unit: &[u8], name: &[u8], given: &[u8]) -> Vec<u8> {
    let mut out = b"{\"unit\":".to_vec();
    out.extend_from_slice(&ctx_core::text::jstr(unit));
    out.extend_from_slice(b",\"name\":");
    out.extend_from_slice(&ctx_core::text::jstr(name));
    if given != name {
        out.extend_from_slice(b",\"given_as\":");
        out.extend_from_slice(&ctx_core::text::jstr(given));
    }
    out.push(b'}');
    out.push(b'\n');
    out
}

/// Today's entry object JSON built from a lane journal entry record.
pub fn entry_object(slug: &[u8], rec: &ctx_core::store_text::Record) -> Vec<u8> {
    let thread = rec.value(b"thread");
    let thread = if thread.is_empty() {
        b"none".to_vec()
    } else {
        thread
    };
    let anchor = rec.value(b"period");
    let knowledge = rec.value(b"knowledge") == b"true";
    let mut out = b"{\"kind\":\"entry\",\"slug\":".to_vec();
    out.extend_from_slice(&ctx_core::text::jstr(slug));
    out.extend_from_slice(b",\"occurrence\":1,\"seq\":1,\"anchor\":");
    out.extend_from_slice(&jstr_or_null(&anchor));
    out.extend_from_slice(b",\"what\":");
    out.extend_from_slice(&jstr_or_null(&rec.value(b"what")));
    out.extend_from_slice(b",\"group\":");
    out.extend_from_slice(&jstr_or_null(&rec.value(b"group")));
    out.extend_from_slice(b",\"rhythm\":");
    out.extend_from_slice(&jstr_or_null(&rec.value(b"rhythm")));
    out.extend_from_slice(b",\"knowledge\":");
    out.extend_from_slice(ctx_core::text::jbool(knowledge));
    out.extend_from_slice(b",\"thread\":");
    out.extend_from_slice(&ctx_core::text::jstr(&thread));
    out.extend_from_slice(b",\"legacy_status\":null,\"refs\":");
    out.extend_from_slice(&jstr_list(&rec_refs(rec)));
    out.extend_from_slice(
        b",\"closers\":[],\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"next\":null}",
    );
    out
}

/// Today's lane record answer JSON: unit, lane, and the entry object.
pub fn lane_record_json(
    unit: &[u8],
    lane: &[u8],
    slug: &[u8],
    rec: &ctx_core::store_text::Record,
) -> Vec<u8> {
    let mut out = b"{\"unit\":".to_vec();
    out.extend_from_slice(&ctx_core::text::jstr(unit));
    out.extend_from_slice(b",\"lane\":");
    out.extend_from_slice(&ctx_core::text::jstr(lane));
    out.extend_from_slice(b",\"entry\":");
    out.extend_from_slice(&entry_object(slug, rec));
    out.push(b'}');
    out.push(b'\n');
    out
}

/// Today's lane report write answer JSON: unit, lane, and the byte count.
pub fn lane_report_json(unit: &[u8], lane: &[u8], bytes: usize) -> Vec<u8> {
    let mut out = b"{\"unit\":".to_vec();
    out.extend_from_slice(&ctx_core::text::jstr(unit));
    out.extend_from_slice(b",\"lane\":");
    out.extend_from_slice(&ctx_core::text::jstr(lane));
    out.extend_from_slice(b",\"bytes\":");
    out.extend_from_slice(bytes.to_string().as_bytes());
    out.push(b'}');
    out.push(b'\n');
    out
}

/// The status of one scope record in the unit namespace, when the record exists and parses.
pub fn scope_status(inputs: &crate::inputs::Inputs, unit: &[u8], scope: &[u8]) -> Option<Vec<u8>> {
    let store = Store::open(&inputs.opened, &inputs.edge, b"unit");
    let key = cat(&[unit, b"/scope/", scope]);
    let Ok(Some(bytes)) = store.record_get(&key) else {
        return None;
    };
    let rec = ctx_core::store_text::parse(&bytes).ok()?;
    let status = rec.value(b"status");
    (!status.is_empty()).then_some(status)
}

/// One core load run: `Ok(bytes)` is the core's answer bytes (the JSON object or the tagged text
/// view), printed as the alias's own transformation needs; a refusal prints and returns its rc.
pub fn load_or_print(
    inputs: &crate::inputs::Inputs,
    unit: &[u8],
    json: bool,
    sink: &mut Output,
) -> Result<(Vec<u8>, Option<Notice>), i32> {
    let mut job = job(inputs, vec![unit.to_vec()], Vec::new(), json);
    job.json = json;
    match records_wire::run(inputs, &Job::RecordLoad(job)) {
        Run::Answered { out, notice, .. } => Ok((out, notice)),
        Run::Refused(r) => {
            sink.err(&refusal::line(&r, Form::Refused));
            Err(refusal::exit_class(&r))
        }
        Run::Failed { rc, err } => {
            sink.err(&err);
            Err(rc)
        }
    }
}

/// The raw JSON object slices of the array at one top-level key of a JSON object: each item of
/// `"key":[...]` as its own bytes (objects, trimmed). Empty when the key or array is absent.
pub fn json_array_objects(json: &[u8], key: &[u8]) -> Vec<Vec<u8>> {
    let mut pat = b"\"".to_vec();
    pat.extend_from_slice(key);
    pat.extend_from_slice(b"\":");
    let Some(at) = find_bytes(json, &pat) else {
        return Vec::new();
    };
    let mut i = at + pat.len();
    while i < json.len() && json[i].is_ascii_whitespace() {
        i += 1;
    }
    if json.get(i) != Some(&b'[') {
        return Vec::new();
    }
    i += 1;
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    while i < json.len() {
        let c = json[i];
        if in_str {
            if esc {
                esc = false;
            } else if c == b'\\' {
                esc = true;
            } else if c == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match c {
            b'"' => in_str = true,
            b'{' | b'[' => {
                if start.is_none() && depth == 0 && c == b'{' {
                    start = Some(i);
                }
                depth += 1;
            }
            b'}' | b']' => {
                if c == b']' && depth == 0 {
                    break;
                }
                depth -= 1;
                if depth == 0 {
                    if let Some(s) = start.take() {
                        out.push(json[s..=i].to_vec());
                    }
                }
            }
            b',' if depth == 0 => {
                if let Some(s) = start.take() {
                    out.push(json[s..i].to_vec());
                }
            }
            _ => {}
        }
        i += 1;
    }
    if let Some(s) = start {
        if s < json.len() {
            out.push(json[s..].to_vec());
        }
    }
    out
}

fn find_bytes(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > hay.len() {
        return None;
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

/// One field's flattened value from a JSON object item, unescaped as `ctx_storage::json::flatten`
/// reads it; `None` when the field is absent or null.
pub fn json_obj_field(obj: &[u8], key: &[u8]) -> Option<Vec<u8>> {
    let flat = ctx_storage::json::flatten(obj).ok()?;
    let mut eq = key.to_vec();
    eq.push(b'=');
    let mut colon = key.to_vec();
    colon.push(b':');
    for line in ctx_storage::json::lines(&flat) {
        if let Some(v) = line.strip_prefix(eq.as_slice()) {
            return Some(v.to_vec());
        }
        if let Some(v) = line.strip_prefix(colon.as_slice()) {
            if v == b"null" {
                return None;
            }
            return Some(v.to_vec());
        }
    }
    None
}

/// The scopes of one core load JSON object selected by the old task list's status word:
/// `todo` waiting, `progress` in hand, `done` concluded, `all` (or empty) every status.
pub fn scopes_json(json: &[u8], status: &[u8]) -> Vec<Vec<u8>> {
    let waiting = json_array_objects(json, b"waiting");
    let in_hand = json_array_objects(json, b"in_hand");
    let concluded = json_array_objects(json, b"concluded_or_dropped");
    match status {
        b"todo" | b"TODO" => waiting,
        b"progress" | b"in_progress" | b"IN_PROGRESS" => in_hand,
        b"done" | b"DONE" => concluded
            .into_iter()
            .filter(|o| json_obj_field(o, b"status").as_deref() == Some(b"concluded"))
            .collect(),
        _ => {
            let mut all = in_hand;
            all.extend(waiting);
            all.extend(concluded);
            all
        }
    }
}

/// The text lines of the core load tagged view whose block tag's section key is one of
/// `sections`: the `<tag>\t` prefix is dropped and only the line text is returned.
pub fn tagged_section_lines(tagged: &[u8], sections: &[&[u8]]) -> Vec<Vec<u8>> {
    let body = tagged.strip_suffix(b"\n").unwrap_or(tagged);
    let mut out = Vec::new();
    if body.is_empty() {
        return out;
    }
    for raw in body.split(|&c| c == b'\n') {
        let Some(tab) = raw.iter().position(|&c| c == b'\t') else {
            continue;
        };
        let tag = &raw[..tab];
        let key = tag.split(|&c| c == b'#').next().unwrap_or(tag);
        if sections.contains(&key) {
            out.push(raw[tab + 1..].to_vec());
        }
    }
    out
}

/// The core load's FINDINGS block lines joined with newlines and one trailing newline.
pub fn findings_block(tagged: &[u8]) -> Vec<u8> {
    let lines = tagged_section_lines(tagged, &[b"findings"]);
    join_lines(&lines)
}

/// Lines joined with newlines and one trailing newline when non-empty.
pub fn join_lines(lines: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for l in lines {
        out.extend_from_slice(l);
        out.push(b'\n');
    }
    out
}

/// The `not said` refused line of a retired flag on the record alias: one line naming what became
/// of the flag and its new act, rc 1.
pub fn refused_line(sink: &mut Output, msg: &[u8]) -> i32 {
    let mut line = b"refused: ".to_vec();
    line.extend_from_slice(msg);
    line.push(b'\n');
    sink.err(&line);
    1
}

/// A flag token's name alone: the stretch before any `=` value.
pub fn flag_name(token: &[u8]) -> Vec<u8> {
    token.split(|&c| c == b'=').next().unwrap_or(token).to_vec()
}

/// The first positional argument that reads as a flag, its flag name alone; none when no
/// positional slot begins with a dash.
pub fn positional_flag(args: &[Vec<u8>]) -> Option<Vec<u8>> {
    args.iter()
        .find(|a| a.first() == Some(&b'-') && a.len() > 1)
        .map(|a| flag_name(a))
}

/// Refuse a flag found in an alias's positional slot, naming the alias, the flag, and how to
/// write the value by place instead, rc 1.
pub fn refuse_positional_flag(act: &[u8], flag: &[u8], next: &[u8], sink: &mut Output) -> i32 {
    let line = cat(&[
        b"refused: ",
        act,
        b": ",
        flag,
        b" is not a flag of the alias; ",
        next,
    ]);
    sink.err(&cat(&[&line, b"\n"]));
    1
}

/// Refuse a flag in an alias's positional slot in the shared unknown-option line, rc 1.
pub fn refuse_slot_flag(label: &[u8], flag: &[u8], sink: &mut Output) -> i32 {
    crate::unit_verbs::wire::unknown(label, flag, sink)
}
