//! ctx unit get: one record entity whole by its path, or one section of a lane document, its
//! REFS included, and --json for the storage function's own answer.

use std::collections::HashMap;

use crate::stream::Output;
use crate::views::Inputs;
use ctx_core::job::{Caller, Job, LaneGet, RecordJob};
use ctx_storage::flags;

use super::records_wire;
use super::wire::{self, line, unknown};

const RECORD_USAGE: &[u8] = b"Usage: ctx unit get <address>... [--json]";

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if records_wire::record_world(inputs) {
        return record_run(inputs, args, sink);
    }
    legacy_run(inputs, args, sink)
}

/// On a record-shaped drawer `ctx unit get` answers the pinned family-three get view through the
/// core's RecordGet job: one or more addresses, the old path form as an alias, and --json. An
/// address of another owner is handed to that owner's get where this build carries it (the store)
/// or named with the command that reads it.
fn record_run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if args.is_empty() {
        return wire::usage(&[RECORD_USAGE, b"help: ctx unit help"], sink);
    }
    const FLAGS: &[flags::Flag] = &[flags::word(b"json")];
    let parsed = match records_wire::parse(args, FLAGS, b"get", b"get", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.is_empty() {
        return wire::usage(&[RECORD_USAGE, b"help: ctx unit help"], sink);
    }
    let json = parsed.flags.iter().any(|f| f.name.as_slice() == b"json");
    let operands = parsed.operands;
    // The shared address walk asks the unit owner for the path after `unit#`, which for the
    // unit's own address is the bare slug: name it as the unit address the core parses.
    for raw in &operands {
        if raw.is_empty() {
            return wire::usage(&[RECORD_USAGE, b"help: ctx unit help"], sink);
        }
    }
    let mut pieces: Vec<Vec<u8>> = Vec::with_capacity(operands.len());
    for raw in &operands {
        let piece = if raw.starts_with(b"store#") {
            cross_store(inputs, raw, json)
        } else if raw.starts_with(b"docs#") {
            cross_docs(inputs, raw, json)
        } else {
            cross_unit(inputs, raw, json)
        };
        match piece {
            Ok(piece) => pieces.push(piece),
            Err((rc, err)) => {
                sink.err(&err);
                return rc;
            }
        }
    }
    if json {
        let mut out = Vec::new();
        if pieces.len() == 1 {
            if let Some(piece) = pieces.first() {
                out.extend_from_slice(piece);
            }
            out.push(b'\n');
        } else {
            out.push(b'[');
            for (i, piece) in pieces.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                out.extend_from_slice(piece);
            }
            out.extend_from_slice(b"]\n");
        }
        sink.out(&out);
    } else {
        for piece in pieces {
            sink.out(&piece);
        }
    }
    0
}

/// One unit-owner address read through the core's RecordGet job, its printed bytes captured for
/// ordering beside another owner's. A refusal is its rc and stderr bytes.
fn cross_unit(
    inputs: &crate::inputs::Inputs,
    raw: &[u8],
    json: bool,
) -> Result<Vec<u8>, (i32, Vec<u8>)> {
    let operand = if !raw.contains(&b'#') && !raw.contains(&b'/') {
        wire::cat(&[b"unit#", raw])
    } else {
        raw.to_vec()
    };
    let job = Job::RecordGet(RecordJob {
        caller: Caller::default(),
        operands: vec![operand],
        flags: Vec::new(),
        stdin: Vec::new(),
        now: inputs.now.clone(),
        today: inputs.date.clone(),
        lane: None,
        json,
    });
    let run = records_wire::run(inputs, &job);
    let mut cap = Output::capture();
    let rc = records_wire::finish(run, inputs, &mut cap);
    if rc != 0 {
        return Err((rc, cap.err_text().to_vec()));
    }
    let mut out = cap.out_text().to_vec();
    if json {
        trim_newline(&mut out);
    }
    Ok(out)
}

/// One store-owner address read: the owner's get on a live record, else its standing removal
/// record's removed answer; without one the address names nothing.
fn cross_store(
    inputs: &crate::inputs::Inputs,
    raw: &[u8],
    json: bool,
) -> Result<Vec<u8>, (i32, Vec<u8>)> {
    let path = raw.strip_prefix(b"store#").unwrap_or_default();
    if path.is_empty() {
        return Err(names_nothing(raw));
    }
    let mut args = vec![path.to_vec()];
    if json {
        args.push(b"--json".to_vec());
    }
    let mut cap = Output::capture();
    let rc = crate::store_verbs::records::get(inputs, &args, &mut cap);
    if rc == 0 {
        let mut out = cap.out_text().to_vec();
        if json {
            trim_newline(&mut out);
        } else {
            ensure_newline(&mut out);
        }
        return Ok(out);
    }
    if let Some((why, at)) = removal_answer(inputs, b"store", path) {
        let (container, name) = match path.iter().position(|&c| c == b'/') {
            Some(p) => (&path[..p], &path[p + 1..]),
            None => (path, &b""[..]),
        };
        return Ok(removed_piece(raw, container, name, &why, &at, json));
    }
    Err(names_nothing(raw))
}

/// One docs-owner address read: the owner's get on a live record, else its standing removal
/// record's removed answer; without one the address names nothing.
fn cross_docs(
    inputs: &crate::inputs::Inputs,
    raw: &[u8],
    json: bool,
) -> Result<Vec<u8>, (i32, Vec<u8>)> {
    let path = raw.strip_prefix(b"docs#").unwrap_or_default();
    let Some(key) = docs_record_key(inputs, path) else {
        return Err(names_nothing(raw));
    };
    let store = ctx_loop::store::Store::open(&inputs.opened, &inputs.edge, b"docs");
    if let Ok(Some(bytes)) = store.record_get(&key) {
        if json {
            let mut o = b"{\"address\":".to_vec();
            o.extend_from_slice(&json_str(raw));
            o.extend_from_slice(b",\"content\":");
            o.extend_from_slice(&json_str(&bytes));
            o.push(b'}');
            return Ok(o);
        }
        let mut out = bytes;
        ensure_newline(&mut out);
        return Ok(out);
    }
    if let Some((why, at)) = removal_answer(inputs, b"docs", &key) {
        return Ok(removed_piece(raw, b"docs", path, &why, &at, json));
    }
    Err(names_nothing(raw))
}

fn names_nothing(raw: &[u8]) -> (i32, Vec<u8>) {
    (
        1,
        wire::cat(&[
            b"refused: get: ",
            raw,
            b" names nothing; check the address\n",
        ]),
    )
}

fn json_str(v: &[u8]) -> Vec<u8> {
    let mut out = vec![b'"'];
    out.extend_from_slice(&wire::jesc(v));
    out.push(b'"');
    out
}

fn ensure_newline(out: &mut Vec<u8>) {
    if !out.is_empty() && out.last() != Some(&b'\n') {
        out.push(b'\n');
    }
}

fn trim_newline(out: &mut Vec<u8>) {
    if out.last() == Some(&b'\n') {
        out.pop();
    }
}

/// One removed answer rendered as the get view's removed text or JSON object.
fn removed_piece(
    address: &[u8],
    container: &[u8],
    name: &[u8],
    why: &[u8],
    at: &[u8],
    json: bool,
) -> Vec<u8> {
    if json {
        let mut out = b"{\"address\":".to_vec();
        out.extend_from_slice(&json_str(address));
        out.extend_from_slice(b",\"container\":");
        out.extend_from_slice(&json_str(container));
        out.extend_from_slice(b",\"name\":");
        out.extend_from_slice(&json_str(name));
        out.extend_from_slice(b",\"status\":\"removed\",\"why\":");
        out.extend_from_slice(&json_str(why));
        out.extend_from_slice(b",\"at\":");
        out.extend_from_slice(&json_str(at));
        out.push(b'}');
        return out;
    }
    let mut out = wire::cat(&[address, b": removed\n"]);
    out.extend_from_slice(&wire::cat(&[b"  why: ", why, b"\n"]));
    out.extend_from_slice(&wire::cat(&[b"  at: ", at, b"\n"]));
    out
}

/// The standing removal record's why and at for one owner record key, when one parses.
fn removal_answer<V: crate::inputs::EdgeValues>(
    values: &V,
    ns: &[u8],
    key: &[u8],
) -> Option<(Vec<u8>, Vec<u8>)> {
    let store = ctx_loop::store::Store::open(values.workspace(), values.edge(), ns);
    let removal_key = ctx_core::record_write::plan::removal_read_key(key);
    let bytes = store.record_get(&removal_key).ok().flatten()?;
    let parsed = ctx_core::record_write::plan::removed_answer(
        ctx_core::contract::Function::RecordGet,
        key,
        Some(&bytes),
    )
    .ok()
    .flatten()?;
    Some((parsed.why, parsed.at))
}

/// The docs blocks whose entries key their records by the entry key.
const DOCS_LIST_BLOCKS: [&[u8]; 21] = [
    b"responsibilities",
    b"contract",
    b"dependencies",
    b"edges",
    b"pitfalls",
    b"patterns",
    b"see_also",
    b"members",
    b"components",
    b"layers",
    b"stages",
    b"deployables",
    b"data_flow",
    b"dependency_rules",
    b"run",
    b"build",
    b"test",
    b"debug",
    b"observability",
    b"areas",
    b"caveats",
];

fn docs_letter_block(c: u8) -> Option<&'static [u8]> {
    match c {
        b'r' => Some(b"contract"),
        b'o' => Some(b"responsibilities"),
        b'p' => Some(b"pitfalls"),
        b'c' => Some(b"caveats"),
        b'd' => Some(b"dependency_rules"),
        b'a' => Some(b"patterns"),
        b'm' => Some(b"components"),
        b'l' => Some(b"layers"),
        b's' => Some(b"stages"),
        b'e' => Some(b"deployables"),
        b'f' => Some(b"data_flow"),
        b'u' => Some(b"run"),
        b'b' => Some(b"build"),
        b't' => Some(b"test"),
        b'g' => Some(b"debug"),
        b'v' => Some(b"observability"),
        b'y' => Some(b"areas"),
        b'n' => Some(b"members"),
        b'i' => Some(b"edges"),
        _ => None,
    }
}

/// The block an id-keyed entry's generated id names, from its suffix letter.
fn docs_id_block(id: &[u8]) -> Option<&'static [u8]> {
    let parts: Vec<&[u8]> = id.split(|&c| c == b'-').collect();
    let last = *parts.last()?;
    if last.len() > 1 {
        let first = *last.first()?;
        let rest = &last[1..];
        if rest.iter().all(u8::is_ascii_digit) {
            if let Some(block) = docs_letter_block(first) {
                return Some(block);
            }
        }
    }
    if last.len() == 5
        && last
            .iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    {
        if let Some(prev) = parts.get(parts.len().saturating_sub(2)) {
            if prev.len() == 1 {
                if let Some(block) = docs_letter_block(prev[0]) {
                    return Some(block);
                }
            }
        }
    }
    None
}

fn pct_decode(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw.get(i) == Some(&b'%') {
            let hex = |b: u8| match b {
                b'0'..=b'9' => Some(b - b'0'),
                b'a'..=b'f' => Some(b - b'a' + 10),
                b'A'..=b'F' => Some(b - b'A' + 10),
                _ => None,
            };
            if let (Some(hi), Some(lo)) = (
                raw.get(i + 1).copied().and_then(hex),
                raw.get(i + 2).copied().and_then(hex),
            ) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        if let Some(&b) = raw.get(i) {
            out.push(b);
        }
        i += 1;
    }
    out
}

/// Map one docs path after `docs#` to its record key under the docs namespace, the same renaming
/// and container mapping the docs module's addresses use.
fn docs_record_key<V: crate::inputs::EdgeValues>(values: &V, path: &[u8]) -> Option<Vec<u8>> {
    let segs: Vec<Vec<u8>> = path.split(|&c| c == b'/').map(pct_decode).collect();
    if segs.is_empty() || segs.iter().any(Vec::is_empty) {
        return None;
    }
    let join = |parts: &[&[u8]]| -> Vec<u8> {
        let mut out = Vec::new();
        for (i, p) in parts.iter().enumerate() {
            if i > 0 {
                out.push(b'/');
            }
            out.extend_from_slice(p);
        }
        out
    };
    let repo = segs.first()?.as_slice();
    let slug = segs.get(1).map(Vec::as_slice);
    match segs.len() {
        1 => {
            let only = repo;
            let sp = only.iter().position(|&c| c == b' ')?;
            let repo = &only[..sp];
            let slug = &only[sp + 1..];
            Some(ctx_core::record_write::rename::normalize_name(&join(&[
                repo, slug,
            ])))
        }
        2 => Some(ctx_core::record_write::rename::normalize_name(&join(&[
            repo, slug?,
        ]))),
        _ => {
            let slug = slug?;
            let container = segs.get(2)?.as_slice();
            if repo == b"repo_version" && segs.len() == 3 && container == b"version" {
                return Some(ctx_core::record_write::rename::normalize_name(&join(&[
                    b"repo_version",
                    slug,
                    b"version",
                ])));
            }
            if container == b"member_source" {
                return Some(ctx_core::record_write::rename::normalize_name(&join(&[
                    repo,
                    slug,
                    b"member_source",
                    b"member_source",
                ])));
            }
            if container == b"rule" {
                if segs.len() <= 3 {
                    return None;
                }
                let id = join(&segs[3..].iter().map(Vec::as_slice).collect::<Vec<_>>());
                let id_seg: Vec<u8> = id
                    .iter()
                    .map(|&c| if c == b'/' { b'-' } else { c })
                    .collect();
                return Some(ctx_core::record_write::rename::normalize_name(&join(&[
                    repo, slug, b"rule", &id_seg,
                ])));
            }
            if segs.len() == 3 && container == b"header" {
                return Some(ctx_core::record_write::rename::normalize_name(&join(&[
                    repo, slug,
                ])));
            }
            if segs.len() == 3 {
                if let Some(block) = docs_id_block(container) {
                    let id = ctx_core::record_write::rename::normalize_name(container);
                    return Some(ctx_core::record_write::rename::normalize_name(&join(&[
                        repo, slug, block, &id,
                    ])));
                }
                let id = ctx_core::record_write::rename::normalize_name(container);
                let mut prefix =
                    ctx_core::record_write::rename::normalize_name(&join(&[repo, slug]));
                prefix.push(b'/');
                let store =
                    ctx_loop::store::Store::open(values.workspace(), values.edge(), b"docs");
                let keys = store.list(&prefix).ok()?;
                return keys
                    .into_iter()
                    .find(|k| k.rsplit(|&c| c == b'/').next() == Some(id.as_slice()));
            }
            if !DOCS_LIST_BLOCKS.contains(&container) {
                return None;
            }
            if segs.len() <= 3 {
                return None;
            }
            let key = join(&segs[3..].iter().map(Vec::as_slice).collect::<Vec<_>>());
            let key_seg: Vec<u8> = key
                .iter()
                .map(|&c| if c == b'/' { b'-' } else { c })
                .collect();
            Some(ctx_core::record_write::rename::normalize_name(&join(&[
                repo, slug, container, &key_seg,
            ])))
        }
    }
}

fn legacy_run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let mut json = false;
    let Some(path) = args.first() else {
        return wire::usage(&[
            b"usage: ctx unit get <unit>/<kind>/<id> [--json]",
            b"prints one record entity whole: <unit>/task/<slug>, <unit>/entry/<slug>, <unit>/finding/<NAME>, <unit>/lane/<lane>/<recipe|report>[/<SECTION>], <unit>/lane/<lane>/journal[/<slug>]",
            b"options:",
            b"  --json      output JSON format",
        ], sink);
    };
    const FLAGS: &[flags::Flag] = &[flags::word(b"json")];
    let mut rd = flags::Reader::new(FLAGS, &args[1..]);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => json = true,
            Ok(flags::Item::Short(s)) => return unknown(b"get", s, sink),
            Ok(flags::Item::Word(w)) => return unknown(b"get", w, sink),
            Ok(flags::Item::Flag { name, value, .. }) => {
                return unknown(b"get", &flags::render(name, value), sink);
            }
            Err(raw) => return unknown(b"get", raw, sink),
        }
    }
    if path.first() == Some(&b'-') {
        return unknown(b"get", path, sink);
    }
    let path = path.clone();
    let Some(sl) = path.iter().position(|&c| c == b'/') else {
        return malformed(&path, sink);
    };
    let unit = path[..sl].to_vec();
    if !wire::slug_ok(&unit) {
        return malformed(&path, sink);
    }
    let rest = path[sl + 1..].to_vec();
    let kind: &[u8];
    let mut lane = Vec::new();
    let mut art = Vec::new();
    let id;
    match rest.split(|&c| c == b'/').next().unwrap_or_default() {
        k @ (b"task" | b"entry" | b"finding") => {
            let Some(p) = rest.iter().position(|&c| c == b'/') else {
                return malformed(&path, sink);
            };
            kind = k;
            id = rest[p + 1..].to_vec();
            if !wire::slug_ok(&id) {
                return malformed(&path, sink);
            }
        }
        b"lane" => {
            let Some(r) = rest.strip_prefix(b"lane/") else {
                return malformed(&path, sink);
            };
            let Some(p) = r.iter().position(|&c| c == b'/') else {
                return malformed(&path, sink);
            };
            lane = r[..p].to_vec();
            if !wire::slug_ok(&lane) || lane.is_empty() {
                return malformed(&path, sink);
            }
            let r = &r[p + 1..];
            let (a, tail) = match r.iter().position(|&c| c == b'/') {
                Some(p) => (r[..p].to_vec(), Some(r[p + 1..].to_vec())),
                None => (r.to_vec(), None),
            };
            art = a;
            match tail {
                None => match art.as_slice() {
                    b"recipe" | b"report" | b"journal" => {
                        kind = b"lane";
                        id = Vec::new();
                    }
                    _ => return malformed(&path, sink),
                },
                Some(t) => {
                    if !wire::slug_ok(&t) || t.is_empty() {
                        return malformed(&path, sink);
                    }
                    id = t;
                    match art.as_slice() {
                        b"recipe" | b"report" => kind = b"claim",
                        b"journal" => kind = b"lentry",
                        _ => return malformed(&path, sink),
                    }
                }
            }
        }
        _ => return malformed(&path, sink),
    }
    let a = if kind == b"task" {
        // the moved family answers from the shared loop, as the task verbs do
        super::task::call(
            inputs,
            &Job::Show(ctx_core::job::Show {
                caller: Caller::default(),
                unit: unit.clone(),
                slug: id.clone(),
            }),
            ctx_storage::LOCK_WAIT,
        )
    } else if kind == b"entry" {
        // the entry read answers from the same core and loop, as the entry verbs do
        super::entry::call(
            inputs,
            &Job::EntryShow(ctx_core::job::EntryShow {
                caller: Caller::default(),
                unit: unit.clone(),
                slug: id.clone(),
            }),
        )
    } else if kind == b"finding" {
        // the finding read answers from the same core and loop, as the finding verbs do
        super::finding::call(
            inputs,
            &Job::FindingShow(ctx_core::job::FindingShow {
                caller: Caller::default(),
                unit: unit.clone(),
                name: id.clone(),
            }),
        )
    } else {
        lane_read(inputs, &unit, &lane, &art)
    };
    if a.rc == 1 && wire::err_has(&a, b"ERR_ENTITY_NOT_FOUND") {
        return absent(&path, sink);
    }
    if a.rc == 0 && art != b"journal" && (kind == b"lane" || kind == b"claim") {
        let flat = ctx_storage::json::flatten(&a.out).unwrap_or_default();
        if ctx_storage::json::lines(&flat).any(|l| l == b"content:null") {
            return absent(&path, sink);
        }
    }
    if a.rc != 0 {
        return wire::through(&a, sink);
    }
    let miss = wire::cat(&[
        b"get: error: '",
        &path[..],
        b"' not found (ERR_ENTITY_NOT_FOUND)",
    ]);
    let body = if json {
        match kind {
            b"claim" => {
                let inp = Inputs {
                    view: b"resolve".to_vec(),
                    kind: b"claim".to_vec(),
                    claim: id.clone(),
                    miss: miss.clone(),
                    unit: unit.clone(),
                    ..Inputs::default()
                };
                let one = match wire::view(&a.out, &inp, sink) {
                    Ok(r) => r,
                    Err(rc) => return rc,
                };
                let mut o = wire::cat(&[
                    b"{\"unit\":\"",
                    &unit[..],
                    b"\",\"lane\":\"",
                    &lane,
                    b"\",\"artifact\":\"",
                    &art,
                    b"\",\"section\":\"",
                    &id,
                    b"\",\"content\":\"",
                ]);
                o.extend_from_slice(&wire::jesc(&one.out));
                o.extend_from_slice(b"\"}\n");
                o
            }
            b"lentry" => {
                let Some(obj) = item_object(&a.out, &id) else {
                    line(&miss, sink);
                    return 1;
                };
                wire::cat(&[
                    b"{\"unit\":\"",
                    &unit[..],
                    b"\",\"lane\":\"",
                    &lane,
                    b"\",\"artifact\":\"journal\",\"entry\":",
                    &obj,
                    b"}\n",
                ])
            }
            _ => a.out.clone(),
        }
    } else {
        match kind {
            b"lane" => {
                let inp = Inputs {
                    view: if art == b"journal" {
                        b"lane_journal".to_vec()
                    } else {
                        b"lane_doc".to_vec()
                    },
                    ..Inputs::default()
                };
                match wire::view(&a.out, &inp, sink) {
                    Ok(r) => r.out,
                    Err(rc) => return rc,
                }
            }
            _ => {
                let inp = Inputs {
                    view: b"resolve".to_vec(),
                    kind: kind.to_vec(),
                    claim: id.clone(),
                    miss: miss.clone(),
                    unit: unit.clone(),
                    ..Inputs::default()
                };
                match wire::view(&a.out, &inp, sink) {
                    Ok(r) => r.out,
                    Err(rc) => return rc,
                }
            }
        }
    };
    wire::ok(&a, &body, sink)
}

/// The get verb's lane address through the core and the loop: the lane.get wire with today's
/// newline, or the refusal line the app prints. The address walk stays the app's; the lane's read
/// is the core's.
fn lane_read(inputs: &crate::inputs::Inputs, unit: &[u8], lane: &[u8], art: &[u8]) -> wire::Answer {
    let job = Job::LaneGet(LaneGet {
        caller: Caller::default(),
        unit: unit.to_vec(),
        lane: lane.to_vec(),
        art: art.to_vec(),
    });
    match wire::job(inputs, &job) {
        wire::Ran::Answered { answer, notice } => {
            let mut out = answer.wire();
            out.push(b'\n');
            wire::Answer {
                rc: 0,
                out,
                err: wire::warning(notice),
            }
        }
        wire::Ran::Refused(r) => wire::Answer {
            rc: ctx_record::refusal::exit_class(&r),
            out: Vec::new(),
            err: ctx_record::refusal::line(&r, ctx_record::refusal::Form::Line),
        },
        wire::Ran::Failed { rc, err } => wire::Answer {
            rc,
            out: Vec::new(),
            err,
        },
    }
}

fn malformed(path: &[u8], sink: &mut Output) -> i32 {
    line(&wire::cat(&[
        b"get: error: malformed path '",
        path,
        b"': <unit>/task/<slug>, <unit>/entry/<slug>, <unit>/finding/<NAME>, <unit>/lane/<lane>/<recipe|report>[/<SECTION>], or <unit>/lane/<lane>/journal[/<slug>] (ERR_INVALID_ARGUMENT)",
    ]), sink);
    1
}

fn absent(path: &[u8], sink: &mut Output) -> i32 {
    line(
        &wire::cat(&[
            b"get: error: '",
            path,
            b"' not found (ERR_ENTITY_NOT_FOUND)",
        ]),
        sink,
    );
    1
}

/// The last lane journal entry object carrying the slug, as the JSON object the answer holds.
fn item_object(answer: &[u8], slug: &[u8]) -> Option<Vec<u8>> {
    let mut kind: HashMap<usize, Vec<u8>> = HashMap::new();
    let mut slugs: HashMap<usize, Vec<u8>> = HashMap::new();
    let flat = ctx_storage::json::flatten(answer).ok()?;
    for line in flat.split(|&c| c == b'\n') {
        let Some(eq) = line.iter().position(|&c| c == b'=') else {
            continue;
        };
        let Some(rest) = line[..eq].strip_prefix(b"items.") else {
            continue;
        };
        let Some(dot) = rest.iter().position(|&c| c == b'.') else {
            continue;
        };
        let Ok(i) = String::from_utf8_lossy(&rest[..dot]).parse::<usize>() else {
            continue;
        };
        match &rest[dot + 1..] {
            b"kind" => {
                kind.insert(i, line[eq + 1..].to_vec());
            }
            b"slug" => {
                slugs.insert(i, line[eq + 1..].to_vec());
            }
            _ => {}
        }
    }
    let mut want = 0;
    for (i, s) in &slugs {
        if s == slug && kind.get(i).is_none_or(|k| k.is_empty() || k == b"entry") {
            want = want.max(*i);
        }
    }
    if want == 0 {
        return None;
    }
    cut_object(answer, want)
}

/// The want-th top level object of the answer's items array, its brackets included.
fn cut_object(answer: &[u8], want: usize) -> Option<Vec<u8>> {
    let k = answer.windows(9).position(|w| w == b"\"items\":[")?;
    let mut i = k + 9;
    let mut inside = false;
    let mut esc = false;
    let mut depth = 0usize;
    let mut cnt = 0usize;
    let mut start = 0usize;
    while i < answer.len() {
        let c = answer[i];
        if inside {
            if esc {
                esc = false;
            } else if c == b'\\' {
                esc = true;
            } else if c == b'"' {
                inside = false;
            }
        } else {
            match c {
                b'"' => inside = true,
                b'{' | b'[' => {
                    if depth == 0 {
                        cnt += 1;
                        start = i;
                    }
                    depth += 1;
                }
                b'}' | b']' => {
                    if depth == 0 {
                        return None;
                    }
                    depth -= 1;
                    if depth == 0 && cnt == want {
                        return Some(answer[start..=i].to_vec());
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{cut_object, docs_record_key};

    fn key_at(root: &[u8], path: &[u8]) -> Option<Vec<u8>> {
        let d = crate::listing::Drawer {
            dir: [root, b"/.contexture"].concat(),
            root: root.to_vec(),
        };
        let app = crate::inputs::app(&d);
        docs_record_key(&app, path)
    }

    #[test]
    fn an_items_object_is_cut_whole() {
        let a = br#"{"items":[{"slug":"a","what":"x"},{"slug":"b","refs":[1,2]}],"next":1}"#;
        assert_eq!(
            cut_object(a, 2).unwrap(),
            br#"{"slug":"b","refs":[1,2]}"#.to_vec()
        );
        assert_eq!(cut_object(a, 3), None);
    }

    #[test]
    fn docs_addresses_map_to_their_record_keys() {
        assert_eq!(
            key_at(b"/none", b"workspace/handbook").unwrap(),
            b"workspace/handbook".to_vec()
        );
        assert_eq!(
            key_at(b"/none", b"workspace/conventions/rule/rust/tests").unwrap(),
            b"workspace/conventions/rule/rust-tests".to_vec()
        );
        assert_eq!(
            key_at(b"/none", b"workspace/handbook/pitfalls/P1").unwrap(),
            b"workspace/handbook/pitfalls/P1".to_vec()
        );
        assert_eq!(
            key_at(b"/none", b"workspace/handbook/pitfalls/first%20run").unwrap(),
            b"workspace/handbook/pitfalls/first-run".to_vec()
        );
        assert_eq!(
            key_at(b"/none", b"workspace/store/store-p1").unwrap(),
            b"workspace/store/pitfalls/store-p1".to_vec()
        );
        assert_eq!(
            key_at(
                b"/none",
                b"workspace/system-map/dependency_rules/system-map-d-k7m2q"
            )
            .unwrap(),
            b"workspace/system-map/dependency_rules/system-map-d-k7m2q".to_vec()
        );
        assert_eq!(
            key_at(b"/none", b"workspace/handbook/header").unwrap(),
            b"workspace/handbook".to_vec()
        );
        assert!(key_at(b"/none", b"workspace/handbook/unknown/x").is_none());
    }
}
