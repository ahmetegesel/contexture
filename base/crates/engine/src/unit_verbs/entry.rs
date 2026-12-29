//! ctx unit entry: one journal entry's block, the journal's entry list, and an entry's closure.
//! The app parses today's arguments and filters, the pure core decides the slug and the filters,
//! the shared loop fetches, and this file renders the answer through today's views and makes
//! today's bytes.

use crate::stream::Output;
use crate::views;
use ctx_core::contract::Notice;
use ctx_core::job::{Caller, EntryClosure, EntryList, EntryShow, Job};
use ctx_loop::store::Store;
use ctx_loop::{Loop, Outcome};
use ctx_record::refusal::{self, Form};
use ctx_storage::flags;

use super::alias;
use super::wire::{self, cat, line, out, unknown};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let Some(sub) = args.first() else {
        return wire::usage(
            &[
                b"usage: ctx unit entry <subcommand> <unit> [args...]",
                b"subcommands: show, list, closure",
            ],
            sink,
        );
    };
    let rest = &args[1..];
    if let Some(unit) = rest.first().filter(|u| u.first() != Some(&b'-')) {
        if super::records_wire::unit_takes_records(inputs, unit) {
            return alias_entry(inputs, sub, rest, sink);
        }
    }
    // the moved path owns the signal cleanup: the loop registers the turn it holds and this
    // handler removes it before the process ends by the signal, as the record engine's Work did
    crate::signals::arm();
    match sub.as_slice() {
        b"show" | b"closure" => one(inputs, sub, rest, sink),
        b"list" => list(inputs, rest, sink),
        other => {
            line(
                &cat(&[
                    b"entry: error: unknown subcommand '",
                    other,
                    b"' (show, list, closure) (ERR_INVALID_ARGUMENT)",
                ]),
                sink,
            );
            1
        }
    }
}

/// The quiet aliases on a record-shaped drawer: show and closure read the entry record through
/// `ctx unit get`, list reads the load's old entries filtered by anchor and group.
fn alias_entry(
    inputs: &crate::inputs::Inputs,
    sub: &[u8],
    rest: &[Vec<u8>],
    sink: &mut Output,
) -> i32 {
    match sub {
        b"show" | b"closure" => alias_entry_get(inputs, sub, rest, sink),
        b"list" => alias_entry_list(inputs, rest, sink),
        _ => 1,
    }
}

fn alias_entry_get(
    inputs: &crate::inputs::Inputs,
    sub: &[u8],
    rest: &[Vec<u8>],
    sink: &mut Output,
) -> i32 {
    let label = cat(&[b"entry ", sub]);
    let Some(unit) = rest.first() else {
        line(&cat(&[&label[..], b": error: missing unit argument"]), sink);
        return 1;
    };
    if unit.first() == Some(&b'-') {
        return unknown(&label, &alias::flag_name(unit), sink);
    }
    if wire::unit_ok(&label, unit, sink) != 0 {
        return 1;
    }
    let Some(slug) = rest.get(1) else {
        line(&cat(&[&label[..], b": error: missing entry slug"]), sink);
        return 1;
    };
    if slug.first() == Some(&b'-') {
        return unknown(&label, &alias::flag_name(slug), sink);
    }
    let mut json = false;
    const JSON_FLAGS: &[flags::Flag] = &[flags::word(b"json")];
    let mut rd = flags::Reader::new(JSON_FLAGS, &rest[2..]);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => json = true,
            Ok(flags::Item::Short(s)) => return unknown(&label, s, sink),
            Ok(flags::Item::Word(w)) => return unknown(&label, w, sink),
            Ok(flags::Item::Flag { raw, .. }) => return unknown(&label, raw, sink),
            Err(raw) => return unknown(&label, raw, sink),
        }
    }
    let address = cat(&[b"unit#", unit, b"/entry/", slug]);
    let f = if json {
        vec![alias::word_flag(b"json")]
    } else {
        Vec::new()
    };
    let job = Job::RecordGet(alias::job(inputs, vec![address], f, json));
    alias::run(inputs, &job, sink)
}

fn alias_entry_list(inputs: &crate::inputs::Inputs, rest: &[Vec<u8>], sink: &mut Output) -> i32 {
    let Some(unit) = rest.first() else {
        line(b"entry list: error: missing unit argument", sink);
        return 1;
    };
    if unit.first() == Some(&b'-') {
        return unknown(b"entry list", &alias::flag_name(unit), sink);
    }
    if wire::unit_ok(b"entry list", unit, sink) != 0 {
        return 1;
    }
    let mut json = false;
    let mut anchor: Option<Vec<u8>> = None;
    let mut group: Option<Vec<u8>> = None;
    const FLAGS: &[flags::Flag] = &[
        flags::word(b"json"),
        flags::value(b"anchor"),
        flags::value(b"group"),
    ];
    let mut rd = flags::Reader::new(FLAGS, &rest[1..]);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => json = true,
            Ok(flags::Item::Flag {
                name: b"anchor",
                value: Some(v),
                ..
            }) => {
                if !v.is_empty() {
                    anchor = Some(v.to_vec());
                }
            }
            Ok(flags::Item::Flag {
                name: b"group",
                value: Some(v),
                ..
            }) => {
                if !v.is_empty() {
                    group = Some(v.to_vec());
                }
            }
            Ok(flags::Item::Short(s)) => return unknown(b"entry list", s, sink),
            Ok(flags::Item::Word(w)) => return unknown(b"entry list", w, sink),
            Ok(flags::Item::Flag { raw, .. }) => return unknown(b"entry list", raw, sink),
            Err(raw) => return unknown(b"entry list", raw, sink),
        }
    }
    let (body, _) = match alias::load_or_print(inputs, unit, true, sink) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let all = alias::json_array_objects(&body, b"old_entries");
    let kept: Vec<Vec<u8>> = all
        .into_iter()
        .filter(|obj| {
            if let Some(a) = &anchor {
                if alias::json_obj_field(obj, b"period").as_deref() != Some(a.as_slice()) {
                    return false;
                }
            }
            if let Some(g) = &group {
                if alias::json_obj_field(obj, b"group").as_deref() != Some(g.as_slice()) {
                    return false;
                }
            }
            true
        })
        .collect();
    if json {
        let mut outb = b"{\"unit\":\"".to_vec();
        outb.extend_from_slice(unit);
        outb.extend_from_slice(b"\",\"entries\":[");
        for (i, item) in kept.iter().enumerate() {
            if i > 0 {
                outb.push(b',');
            }
            outb.extend_from_slice(item);
        }
        outb.extend_from_slice(b"]}\n");
        out(&outb, sink);
        return 0;
    }
    let mut lines = Vec::new();
    for obj in &kept {
        let slug = alias::json_obj_field(obj, b"slug").unwrap_or_default();
        let what = alias::json_obj_field(obj, b"what").unwrap_or_default();
        let group = alias::json_obj_field(obj, b"group").unwrap_or_default();
        let mut l = slug;
        if !group.is_empty() {
            l.extend_from_slice(b" [");
            l.extend_from_slice(&group);
            l.push(b']');
        }
        l.extend_from_slice(b": ");
        l.extend_from_slice(&what);
        lines.push(l);
    }
    out(&alias::join_lines(&lines), sink);
    0
}

fn one(inputs: &crate::inputs::Inputs, sub: &[u8], rest: &[Vec<u8>], sink: &mut Output) -> i32 {
    let label = cat(&[b"entry ", sub]);
    let Some(unit) = rest.first() else {
        line(&cat(&[&label[..], b": error: missing unit argument"]), sink);
        return 1;
    };
    if wire::unit_ok(&label, unit, sink) != 0 {
        return 1;
    }
    let Some(slug) = rest.get(1) else {
        line(&cat(&[&label[..], b": error: missing entry slug"]), sink);
        return 1;
    };
    let mut json = false;
    let flags_json: &[flags::Flag] = &[flags::word(b"json")];
    let mut rd = flags::Reader::new(flags_json, &rest[2..]);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => json = true,
            Ok(flags::Item::Short(s)) => return unknown(&label, s, sink),
            Ok(flags::Item::Word(w)) => return unknown(&label, w, sink),
            Ok(flags::Item::Flag { raw, .. }) => return unknown(&label, raw, sink),
            Err(raw) => return unknown(&label, raw, sink),
        }
    }
    let (job, view): (Job, &[u8]) = if sub == b"show" {
        (
            Job::EntryShow(EntryShow {
                caller: Caller::default(),
                unit: unit.clone(),
                slug: slug.clone(),
            }),
            b"entry_show",
        )
    } else {
        (
            Job::EntryClosure(EntryClosure {
                caller: Caller::default(),
                unit: unit.clone(),
                slug: slug.clone(),
            }),
            b"closure",
        )
    };
    carry(inputs, &job, json, view, sink)
}

fn list(inputs: &crate::inputs::Inputs, rest: &[Vec<u8>], sink: &mut Output) -> i32 {
    let Some(unit) = rest.first() else {
        line(b"entry list: error: missing unit argument", sink);
        return 1;
    };
    if wire::unit_ok(b"entry list", unit, sink) != 0 {
        return 1;
    }
    let mut json = false;
    let mut cargs = Vec::new();
    const FLAGS: &[flags::Flag] = &[
        flags::word(b"json"),
        flags::value(b"anchor"),
        flags::value(b"group"),
    ];
    let mut rd = flags::Reader::new(FLAGS, &rest[1..]);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => json = true,
            Ok(flags::Item::Flag {
                raw,
                name: b"anchor",
                value: Some(v),
            }) => {
                if !v.is_empty() {
                    cargs.push(raw.to_vec());
                }
            }
            Ok(flags::Item::Flag {
                raw,
                name: b"group",
                value: Some(v),
            }) => {
                if !v.is_empty() {
                    cargs.push(raw.to_vec());
                }
            }
            Ok(flags::Item::Short(s)) => return unknown(b"entry list", s, sink),
            Ok(flags::Item::Word(w)) => return unknown(b"entry list", w, sink),
            Ok(flags::Item::Flag { raw, .. }) => return unknown(b"entry list", raw, sink),
            Err(raw) => return unknown(b"entry list", raw, sink),
        }
    }
    let job = Job::EntryList(EntryList {
        caller: Caller::default(),
        unit: unit.clone(),
        filters: cargs,
    });
    carry(inputs, &job, json, b"entry_list", sink)
}

/// The three reads' answer from the core and the loop, for a caller that renders it itself (the
/// unit get verb's entry address): the answer's wire bytes with today's newline, or the refusal
/// the app prints.
pub(crate) fn call(inputs: &crate::inputs::Inputs, job: &Job) -> wire::Answer {
    // today's in-process record call armed the signal cleanup for every function, reads included
    crate::signals::arm();
    let ran = run_job(inputs, job);
    wire::Answer {
        rc: ran.rc,
        out: ran.out,
        err: ran.err,
    }
}

/// One read's run through the loop and today's rendering: the answer's wire bytes or the view's
/// text, then the storage's notice; a refusal through the one renderer and its exit class.
fn carry(
    inputs: &crate::inputs::Inputs,
    job: &Job,
    json: bool,
    view: &[u8],
    sink: &mut Output,
) -> i32 {
    let ran = run_job(inputs, job);
    if !ran.answered {
        sink.err(&ran.err);
        return ran.rc;
    }
    let body: Vec<u8> = if json {
        ran.out
    } else {
        let inp = views::Inputs {
            view: view.to_vec(),
            ..views::Inputs::default()
        };
        match wire::view(&ran.out, &inp, sink) {
            Ok(r) => {
                if r.rc != 0 {
                    sink.err(&r.err);
                    return r.rc;
                }
                r.out
            }
            Err(rc) => return rc,
        }
    };
    out(&body, sink);
    sink.err(&ran.err);
    0
}

/// What one run left, before the app's text: the answer body (never empty when answered), the
/// notice or refusal line, the exit class, and whether the core answered.
struct Ran {
    rc: i32,
    out: Vec<u8>,
    err: Vec<u8>,
    answered: bool,
}

/// The loop's run turned into the app's facts.
fn run_job(inputs: &crate::inputs::Inputs, job: &Job) -> Ran {
    let store = Store::open(&inputs.root, b"unit");
    let bin = ctx_storage::drawer::engine_bin(&inputs.drawer);
    match Loop::new(store, inputs.who, bin, ctx_storage::LOCK_WAIT).run(job) {
        Outcome::Answered {
            answer, landing, ..
        } => {
            let mut out = answer.wire();
            out.push(b'\n');
            Ran {
                rc: 0,
                out,
                err: notice(landing.notice),
                answered: true,
            }
        }
        Outcome::Refused(r) => Ran {
            rc: refusal::exit_class(&r),
            out: Vec::new(),
            err: refusal::line(&r, Form::Line),
            answered: false,
        },
        Outcome::LandingRefused { refusal, .. } => Ran {
            rc: refusal::exit_class(&refusal),
            out: Vec::new(),
            err: refusal::line(&refusal, Form::Line),
            answered: false,
        },
        Outcome::TurnFailed(f) => {
            let label = job.function().name().to_vec();
            let msg = f.stderr.strip_prefix(b"unit: error: ").unwrap_or(&f.stderr);
            Ran {
                rc: f.rc,
                out: Vec::new(),
                err: cat(&[&label, b": error: ", msg]),
                answered: false,
            }
        }
        // the three reads ask for nothing this build refuses to carry out, and a landed plan
        // always brings its answer; a run that answers otherwise is a contract breach
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => Ran {
            rc: 2,
            out: Vec::new(),
            err: b"entry: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)\n"
                .to_vec(),
            answered: false,
        },
    }
}

/// The record's notice after the answer, one kind today.
fn notice(n: Option<Notice>) -> Vec<u8> {
    match n {
        Some(Notice::DeprecatedRoot) => wire::DEPRECATED_WARNING.to_vec(),
        None => Vec::new(),
    }
}
