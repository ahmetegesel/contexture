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

/// The status of one scope record in the unit namespace, when the record exists and parses.
pub fn scope_status(inputs: &crate::inputs::Inputs, unit: &[u8], scope: &[u8]) -> Option<Vec<u8>> {
    let store = Store::open(&inputs.root, b"unit");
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
