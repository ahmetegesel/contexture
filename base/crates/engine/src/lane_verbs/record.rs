//! ctx lane record: an append-only lane journal event, its refs, and its thread, isolated
//! from the unit's main journal.

use ctx_storage::flags;

use ctx_core::contract::Answer;
use ctx_core::job::{Caller, Job, LaneRecord, Refs};

use crate::unit_verbs::refs_wire;
use crate::unit_verbs::wire::{self, cat, line};
use crate::unit_verbs::write_wire::{self, Payload};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let lbl = b"lane record".to_vec();
    if args.len() < 2 {
        line(b"usage: ctx lane record <unit> <lane-slug> --what=\"...\" [--slug=...] [--thread=...] [--ref=...]");
        return 1;
    }
    let unit = args[0].clone();
    if !wire::slug_ok(&unit) {
        return fail(&lbl, &cat(&[b"malformed unit '", &unit, b"'"]));
    }
    let lane = args[1].clone();
    if !wire::slug_ok(&lane) {
        return fail(&lbl, &cat(&[b"malformed lane '", &lane, b"'"]));
    }
    let mut what: Vec<u8> = Vec::new();
    let mut slug: Vec<u8> = Vec::new();
    let mut thread: Vec<u8> = b"none".to_vec();
    let mut json = false;
    let mut refs: Vec<Vec<u8>> = Vec::new();
    let mut positional = 0;
    const FLAGS: &[flags::Flag] = &[
        flags::value(b"what"),
        flags::value(b"slug"),
        flags::value(b"thread"),
        flags::value(b"ref"),
        flags::word(b"json"),
    ];
    let mut rd = flags::Reader::new(FLAGS, &args[2..]);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Short(b"-w")) => {
                if let Some(v) = rd.raw() {
                    what = v.to_vec();
                }
            }
            Ok(flags::Item::Short(b"-s")) => {
                if let Some(v) = rd.raw() {
                    slug = v.to_vec();
                }
            }
            Ok(flags::Item::Short(b"-t")) => {
                if let Some(v) = rd.raw() {
                    thread = v.to_vec();
                }
            }
            Ok(flags::Item::Short(b"-r")) => {
                if let Some(v) = rd.raw() {
                    refs.push(v.to_vec());
                }
            }
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => json = true,
            Ok(flags::Item::Flag {
                name: b"what",
                value: Some(v),
                ..
            }) => what = v.to_vec(),
            Ok(flags::Item::Flag {
                name: b"slug",
                value: Some(v),
                ..
            }) => slug = v.to_vec(),
            Ok(flags::Item::Flag {
                name: b"thread",
                value: Some(v),
                ..
            }) => thread = v.to_vec(),
            Ok(flags::Item::Flag {
                name: b"ref",
                value: Some(v),
                ..
            }) => refs.push(v.to_vec()),
            Ok(flags::Item::Word(w)) => {
                positional += 1;
                if positional > 1 {
                    return wire::unknown(&lbl, w);
                }
                if what.is_empty() {
                    what = w.to_vec();
                }
            }
            Ok(flags::Item::Short(s)) => return wire::unknown(&lbl, s),
            Ok(flags::Item::Flag { raw, .. }) => return wire::unknown(&lbl, raw),
            Err(raw) => return wire::unknown(&lbl, raw),
        }
    }
    if what.is_empty() {
        line(b"lane record: error: missing required --what parameter");
        return 1;
    }
    for v in [&what, &thread, &slug] {
        if v.contains(&b'\r') {
            line(b"ERROR: embedded carriage return in a field value (the dialect is LF)");
            return 1;
        }
    }
    for (f, v) in [
        (b"--what".as_slice(), &what),
        (b"--thread", &thread),
        (b"--slug", &slug),
    ] {
        if v.contains(&b'\n') {
            line(&cat(&[b"ERROR: embedded newline in ", f, b" (one line)"]));
            return 1;
        }
    }
    if thread.is_empty() || thread == b"true" || thread == b"false" {
        line(&cat(&[
            b"ERROR: THREAD malformed: [",
            &thread,
            b"] (what the lane awaits, or none)",
        ]));
        return 1;
    }
    for r in &refs {
        if r.contains(&b'\r') {
            line(b"ERROR: embedded carriage return in a field value (the dialect is LF)");
            return 1;
        }
        if r.contains(&b'\n') {
            line(b"ERROR: embedded newline in --ref (one line)");
            return 1;
        }
        if let Some(rc) = refs_wire::ok(root, &lbl, r, &unit) {
            return rc;
        }
    }
    if !slug.is_empty() && !wire::slug_ok(&slug) {
        line(&cat(&[
            b"lane record: error: malformed entry slug '",
            &slug,
            b"' (ERR_INVALID_ARGUMENT)",
        ]));
        return 1;
    }

    // today's payload made the verb's scratch and held the UTF-8 checks; the values then ride in
    // the job, the core decides, and the shared loop fetches, takes the turn, lands, and tells
    let mut p = Payload::new(&lbl);
    let mut staged = p.kv(root, b"what", &what);
    if staged.is_ok() {
        staged = p.kv(root, b"thread", &thread);
    }
    let listed: Vec<&[u8]> = refs.iter().map(|r| r.as_slice()).collect();
    if staged.is_ok() {
        staged = p.list(root, b"refs", &listed);
    }
    if !slug.is_empty() && staged.is_ok() {
        staged = p.kv(root, b"slug", &slug);
    }
    if staged.is_ok() {
        staged = p.kv(root, b"date", &inputs.date);
    }
    if staged.is_ok() {
        staged = p.kv(root, b"epoch", &inputs.epoch);
    }
    if let Err(rc) = staged {
        return rc;
    }
    let job = Job::LaneRecord(LaneRecord {
        caller: Caller::default(),
        unit: unit.clone(),
        lane: lane.clone(),
        what: Some(what),
        thread: Some(thread),
        refs: Some(Refs::Handed(refs)),
        slug: if slug.is_empty() { None } else { Some(slug) },
        date: Some(inputs.date.clone()),
        epoch: Some(inputs.epoch.clone()),
    });
    match wire::job(inputs, &job) {
        wire::Ran::Answered { answer, notice } => {
            if json {
                let wire = answer.wire();
                wire::out(&wire);
                if !wire.ends_with(b"\n") {
                    wire::out(b"\n");
                }
            } else {
                let recorded = match &*answer {
                    Answer::LaneRecorded { entry, .. } => write_wire::field(entry, b"slug"),
                    _ => Vec::new(),
                };
                wire::out(&cat(&[
                    b"lane entry recorded: ",
                    &recorded,
                    b" in ",
                    &unit,
                    b"/",
                    &lane,
                    b"\n",
                ]));
            }
            let _ = std::io::Write::write_all(&mut std::io::stderr(), &wire::warning(notice));
            0
        }
        wire::Ran::Refused(r) => wire::refused(&r),
        wire::Ran::Failed { rc, err } => {
            let _ = std::io::Write::write_all(&mut std::io::stderr(), &err);
            rc
        }
    }
}

fn fail(lbl: &[u8], m: &[u8]) -> i32 {
    line(&crate::refuse::body(lbl, Some(b"ERR_INVALID_ARGUMENT"), m));
    1
}
