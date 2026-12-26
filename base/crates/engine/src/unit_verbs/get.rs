//! ctx unit get: one record entity whole by its path, or one section of a lane document, its
//! REFS included, and --json for the storage function's own answer.

use std::collections::HashMap;

use crate::stream::Output;
use crate::views::Inputs;
use ctx_core::job::{Caller, Job, LaneGet};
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
    use ctx_core::job::{Caller, Job, RecordJob};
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
    let non_unit = parsed
        .operands
        .iter()
        .any(|a| a.starts_with(b"store#") || a.starts_with(b"docs#"));
    if non_unit {
        if parsed.operands.len() == 1 && parsed.operands[0].starts_with(b"store#") {
            let path = parsed.operands[0]
                .strip_prefix(b"store#")
                .unwrap_or_default();
            let mut forward: Vec<Vec<u8>> = vec![path.to_vec()];
            if json {
                forward.push(b"--json".to_vec());
            }
            return crate::store_verbs::records::get(inputs, &forward, sink);
        }
        if parsed.operands.len() == 1 {
            let addr = &parsed.operands[0];
            if let Some(rest) = addr.strip_prefix(b"docs#") {
                line(
                    &wire::cat(&[
                        b"refused: get: docs#",
                        rest,
                        b" is read by its owner (ctx docs get <repo>/<slug>/<key>); ctx unit get reads the unit module's records",
                    ]),
                    sink,
                );
                return 1;
            }
        }
        line(
            b"refused: get: another owner's address is read by its own command; read the unit module's records with ctx unit get <address>...",
            sink,
        );
        return 1;
    }
    // The shared address walk asks the unit owner for the path after `unit#`, which for the
    // unit's own address is the bare slug: name it as the unit address the core parses.
    let operands: Vec<Vec<u8>> = parsed
        .operands
        .into_iter()
        .map(|a| {
            if !a.contains(&b'#') && !a.contains(&b'/') {
                wire::cat(&[b"unit#", &a])
            } else {
                a
            }
        })
        .collect();
    let job = Job::RecordGet(RecordJob {
        caller: Caller::default(),
        operands,
        flags: parsed.flags,
        stdin: Vec::new(),
        now: inputs.now.clone(),
        today: inputs.date.clone(),
        lane: None,
        json,
    });
    let run = records_wire::run(inputs, &job);
    records_wire::finish(run, inputs, sink)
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
    use super::cut_object;

    #[test]
    fn an_items_object_is_cut_whole() {
        let a = br#"{"items":[{"slug":"a","what":"x"},{"slug":"b","refs":[1,2]}],"next":1}"#;
        assert_eq!(
            cut_object(a, 2).unwrap(),
            br#"{"slug":"b","refs":[1,2]}"#.to_vec()
        );
        assert_eq!(cut_object(a, 3), None);
    }
}
