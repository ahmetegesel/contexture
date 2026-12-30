//! ctx unit task: the backlog's eight verbs, each with its argument wire, its refusals, the
//! receipt its write lands, and the task-landing point's hooks. The app parses the flags and
//! hands the job in, the pure core decides, the shared loop fetches, takes the turn, lands, and
//! gives the turn back, the core answers with data, and this file makes today's text, tells the
//! task-landing hooks through the loop's telling after that text, and chooses the exit code.

use crate::stream::Output;
use crate::views;
use ctx_core::contract::{HookTell, Notice};
use ctx_core::job::{Add, Caller, Complete, Drop, Job, List, Move, Refs, Show, Update};
use ctx_loop::store::Store;
use ctx_loop::{Loop, Outcome};
use ctx_record::refusal::{self, Form};
use ctx_storage::flags;
use std::time::Duration;

use super::alias;
use super::refs_wire;
use super::wire::{self, cat, line, out, unknown};
use super::write_wire;

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    run_waiting(inputs, args, ctx_storage::LOCK_WAIT, sink)
}

/// The command line's task verb handed the wait for its turn: the product wrapper passes the
/// one constant, and a direct command line test hands in a short wait.
pub fn run_waiting(
    inputs: &crate::inputs::Inputs,
    args: &[Vec<u8>],
    wait: Duration,
    sink: &mut Output,
) -> i32 {
    let Some(sub) = args.first() else {
        return wire::usage(
            &[
                b"usage: ctx unit task <subcommand> <unit> [args...]",
                b"subcommands: add, update, start, complete, reopen, drop, list, show",
            ],
            sink,
        );
    };
    let rest = &args[1..];
    if let Some(unit) = rest.first().filter(|u| u.first() != Some(&b'-')) {
        if super::records_wire::unit_takes_records(inputs, unit) {
            return alias_dispatch(inputs, sub, rest, sink);
        }
    }
    // the moved path owns the signal cleanup: the loop registers the turn it holds and this
    // handler removes it before the process ends by the signal, as the record engine's Work did
    crate::signals::arm();
    match sub.as_slice() {
        b"add" | b"update" => field(inputs, sub, rest, wait, sink),
        b"start" | b"complete" | b"reopen" | b"drop" | b"show" => {
            status(inputs, sub, rest, wait, sink)
        }
        b"list" => list(inputs, rest, wait, sink),
        // dispatch refuses an unknown word first, so only a dash first argument reaches this
        // arm: it is no subcommand slot, and the shell answered it with this line
        other if other.first() == Some(&b'-') => {
            line(&cat(&[b"task: error: unknown subcommand '", other, b"' (add, update, start, complete, reopen, drop, list, show) (ERR_INVALID_ARGUMENT)"]), sink);
            1
        }
        _ => 1,
    }
}

/// task add, task update: the declared fields, an update's no-field refusal, and the landing hooks.
fn field(
    inputs: &crate::inputs::Inputs,
    sub: &[u8],
    rest: &[Vec<u8>],
    wait: Duration,
    sink: &mut Output,
) -> i32 {
    let root = &inputs.root[..];
    let label = cat(&[b"task ", sub]);
    let Some(unit) = rest.first() else {
        line(&cat(&[&label, b": error: missing unit argument"]), sink);
        return 1;
    };
    if wire::unit_ok(&label, unit, sink) != 0 {
        return 1;
    }
    let mut i = 1;
    let mut slug: Vec<u8> = Vec::new();
    if let Some(s) = rest.get(i).filter(|s| s.first() != Some(&b'-')) {
        slug = s.clone();
        i += 1;
    }
    let mut objective: Vec<u8> = Vec::new();
    let mut has_objective = false;
    let mut desc: Vec<u8> = Vec::new();
    let mut criteria: Vec<u8> = Vec::new();
    let mut details: Vec<u8> = Vec::new();
    let mut refs: Vec<u8> = Vec::new();
    let mut has_refs = false;
    let mut json = false;
    const FLAGS: &[flags::Flag] = &[
        flags::value(b"objective"),
        flags::value(b"desc"),
        flags::value(b"description"),
        flags::value(b"criteria"),
        flags::value(b"details"),
        flags::value(b"refs"),
        flags::word(b"json"),
    ];
    let mut rd = flags::Reader::new(FLAGS, &rest[i..]);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"objective",
                value: Some(v),
                ..
            }) => {
                objective = v.to_vec();
                has_objective = true;
            }
            Ok(flags::Item::Short(b"-o")) => {
                if let Some(v) = rd.raw() {
                    objective = v.to_vec();
                    has_objective = true;
                }
            }
            Ok(flags::Item::Flag {
                name: b"desc" | b"description",
                value: Some(v),
                ..
            }) => desc = v.to_vec(),
            Ok(flags::Item::Short(b"-d")) => {
                if let Some(v) = rd.raw() {
                    desc = v.to_vec();
                }
            }
            Ok(flags::Item::Flag {
                name: b"criteria",
                value: Some(v),
                ..
            }) => criteria = v.to_vec(),
            Ok(flags::Item::Short(b"-c")) => {
                if let Some(v) = rd.raw() {
                    criteria = v.to_vec();
                }
            }
            Ok(flags::Item::Flag {
                name: b"details",
                value: Some(v),
                ..
            }) => details = v.to_vec(),
            Ok(flags::Item::Flag {
                name: b"refs",
                value: Some(v),
                ..
            }) => {
                refs = v.to_vec();
                has_refs = true;
            }
            Ok(flags::Item::Short(b"-r")) => {
                if let Some(v) = rd.raw() {
                    refs = v.to_vec();
                    has_refs = true;
                }
            }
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
    if slug.is_empty() {
        line(&cat(&[&label, b": error: missing task slug"]), sink);
        return 1;
    }
    if !wire::slug_ok(&slug) {
        line(&cat(&[
            b"task: error: malformed task slug '",
            &slug,
            b"' (letters, digits, underscore, dash; starts alphanumeric) (ERR_INVALID_ARGUMENT)",
        ]), sink);
        return 1;
    }
    if sub == b"add" && objective.is_empty() {
        line(
            b"task add: error: missing required --objective parameter",
            sink,
        );
        return 1;
    }
    for v in [&objective, &desc, &criteria, &details, &refs] {
        if v.contains(&b'\r') {
            line(
                b"ERROR: embedded carriage return in a field value (the dialect is LF)",
                sink,
            );
            return 1;
        }
    }
    if let Some(rc) = write_wire::no_nl(b"--objective", &objective, sink)
        .or_else(|| write_wire::no_nl(b"--refs", &refs, sink))
    {
        return rc;
    }
    let mut fields = Fields::new(root);
    if sub == b"add" {
        if let Some(rc) = fields.kv(b"objective", &objective, sink) {
            return rc;
        }
        for (k, v) in [
            (b"desc".as_slice(), &desc),
            (b"criteria", &criteria),
            (b"details", &details),
        ] {
            if !v.is_empty() {
                if let Some(rc) = fields.kv(k, v, sink) {
                    return rc;
                }
            }
        }
        let split = refs_split(&refs);
        if let Some(rc) = refs_check(inputs, &label, unit, &split, sink) {
            return rc;
        }
        if let Some(rc) = fields.list(b"refs", &split, sink) {
            return rc;
        }
        let text = cat(&[b"task added: ", &slug, b" (TODO)\n"]);
        let job = Job::Add(Add {
            caller: Caller::default(),
            unit: unit.clone(),
            slug,
            objective: Some(objective),
            description: (!desc.is_empty()).then_some(desc),
            criteria: (!criteria.is_empty()).then_some(criteria),
            details: (!details.is_empty()).then_some(details),
            refs: Some(Refs::Handed(split)),
        });
        return carry(inputs, &job, json, Some(&text), None, wait, sink);
    }
    let mut nfield = 0;
    if has_objective && !objective.is_empty() {
        if let Some(rc) = fields.kv(b"objective", &objective, sink) {
            return rc;
        }
        nfield = 1;
    }
    for (k, v) in [
        (b"desc".as_slice(), &desc),
        (b"criteria", &criteria),
        (b"details", &details),
    ] {
        if !v.is_empty() {
            if let Some(rc) = fields.kv(k, v, sink) {
                return rc;
            }
            nfield = 1;
        }
    }
    let split = refs_split(&refs);
    if has_refs {
        if let Some(rc) = refs_check(inputs, &label, unit, &split, sink) {
            return rc;
        }
        if let Some(rc) = fields.list(b"refs", &split, sink) {
            return rc;
        }
        nfield = 1;
    }
    if nfield == 0 {
        line(b"task update: error: no field to update (give --objective, --desc, --criteria, --details, or --refs) (ERR_INVALID_ARGUMENT)", sink);
        return 1;
    }
    let text = cat(&[b"task updated: ", &slug, b"\n"]);
    let job = Job::Update(Update {
        caller: Caller::default(),
        unit: unit.clone(),
        slug,
        objective: (has_objective && !objective.is_empty()).then_some(objective),
        description: (!desc.is_empty()).then_some(desc),
        criteria: (!criteria.is_empty()).then_some(criteria),
        details: (!details.is_empty()).then_some(details),
        refs: has_refs.then_some(Refs::Handed(split)),
    });
    carry(inputs, &job, json, Some(&text), None, wait, sink)
}

/// task start, complete, reopen, drop, show: one status move per verb, its receipt, and its hook.
fn status(
    inputs: &crate::inputs::Inputs,
    sub: &[u8],
    rest: &[Vec<u8>],
    wait: Duration,
    sink: &mut Output,
) -> i32 {
    let root = &inputs.root[..];
    let label = cat(&[b"task ", sub]);
    let Some(unit) = rest.first() else {
        line(&cat(&[&label, b": error: missing unit argument"]), sink);
        return 1;
    };
    if wire::unit_ok(&label, unit, sink) != 0 {
        return 1;
    }
    let Some(slug) = rest.get(1) else {
        line(&cat(&[&label, b": error: missing task slug"]), sink);
        return 1;
    };
    let mut evidence: Vec<u8> = Vec::new();
    let mut reason: Vec<u8> = b"task dropped".to_vec();
    let mut json = false;
    let mut npos = 0;
    const FLAGS: &[flags::Flag] = &[
        flags::value(b"evidence"),
        flags::value(b"reason"),
        flags::word(b"json"),
    ];
    let mut rd = flags::Reader::new(FLAGS, &rest[2..]);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"evidence",
                value: Some(v),
                ..
            }) if sub == b"complete" => evidence = v.to_vec(),
            Ok(flags::Item::Short(b"-e")) if sub == b"complete" => {
                if let Some(v) = rd.raw() {
                    evidence = v.to_vec();
                }
            }
            Ok(flags::Item::Flag {
                name: b"reason",
                value: Some(v),
                ..
            }) if sub == b"drop" => reason = v.to_vec(),
            Ok(flags::Item::Short(b"-r")) if sub == b"drop" => {
                if let Some(v) = rd.raw() {
                    reason = v.to_vec();
                }
            }
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => json = true,
            Ok(flags::Item::Short(s)) => return unknown(&label, s, sink),
            Ok(flags::Item::Word(w)) if sub == b"complete" || sub == b"drop" => {
                npos += 1;
                if npos != 1 {
                    return unknown(&label, w, sink);
                }
                if sub == b"complete" {
                    if evidence.is_empty() {
                        evidence = w.to_vec();
                    }
                } else if !w.is_empty() {
                    reason = w.to_vec();
                }
            }
            Ok(flags::Item::Word(w)) => return unknown(&label, w, sink),
            Ok(flags::Item::Flag { raw, .. }) => return unknown(&label, raw, sink),
            Err(raw) => return unknown(&label, raw, sink),
        }
    }
    if !wire::slug_ok(slug) {
        line(&cat(&[
            b"task: error: malformed task slug '",
            slug,
            b"' (letters, digits, underscore, dash; starts alphanumeric) (ERR_INVALID_ARGUMENT)",
        ]), sink);
        return 1;
    }
    match sub {
        b"start" | b"reopen" => {
            if let Some(rc) = write_wire::scratch(root, sink) {
                return rc;
            }
            let job = if sub == b"start" {
                Job::Start(Move {
                    caller: Caller::default(),
                    unit: unit.clone(),
                    slug: slug.clone(),
                })
            } else {
                Job::Reopen(Move {
                    caller: Caller::default(),
                    unit: unit.clone(),
                    slug: slug.clone(),
                })
            };
            let text = if sub == b"start" {
                cat(&[b"task started: ", slug, b" (IN_PROGRESS)\n"])
            } else {
                cat(&[b"task reopened: ", slug, b" (TODO)\n"])
            };
            carry(inputs, &job, json, Some(&text), None, wait, sink)
        }
        b"show" => {
            if let Some(rc) = write_wire::scratch(root, sink) {
                return rc;
            }
            let job = Job::Show(Show {
                caller: Caller::default(),
                unit: unit.clone(),
                slug: slug.clone(),
            });
            carry(inputs, &job, json, None, Some(b"task_show"), wait, sink)
        }
        b"complete" => {
            if evidence.is_empty() {
                line(
                    b"task complete: error: missing required --evidence parameter",
                    sink,
                );
                return 1;
            }
            if evidence.contains(&b'\r') {
                line(
                    b"ERROR: embedded carriage return in a field value (the dialect is LF)",
                    sink,
                );
                return 1;
            }
            if let Some(rc) = write_wire::no_nl(b"--evidence", &evidence, sink) {
                return rc;
            }
            let mut fields = Fields::new(root);
            if let Some(rc) = fields.kv(b"evidence", &evidence, sink) {
                return rc;
            }
            if let Some(rc) = fields.kv(b"date", &inputs.date, sink) {
                return rc;
            }
            let job = Job::Complete(Complete {
                caller: Caller::default(),
                unit: unit.clone(),
                slug: slug.clone(),
                evidence: Some(evidence),
                date: Some(inputs.date.clone()),
            });
            let text = cat(&[b"task completed: ", slug, b" (DONE)\n"]);
            carry(inputs, &job, json, Some(&text), None, wait, sink)
        }
        _ => {
            if reason.contains(&b'\r') {
                line(
                    b"ERROR: embedded carriage return in a field value (the dialect is LF)",
                    sink,
                );
                return 1;
            }
            if let Some(rc) = write_wire::no_nl(b"--reason", &reason, sink) {
                return rc;
            }
            let mut fields = Fields::new(root);
            if let Some(rc) = fields.kv(b"reason", &reason, sink) {
                return rc;
            }
            if let Some(rc) = fields.kv(b"date", &inputs.date, sink) {
                return rc;
            }
            let job = Job::Drop(Drop {
                caller: Caller::default(),
                unit: unit.clone(),
                slug: slug.clone(),
                reason: Some(reason),
                date: Some(inputs.date.clone()),
            });
            let text = cat(&[b"task dropped: ", slug, b"\n"]);
            carry(inputs, &job, json, Some(&text), None, wait, sink)
        }
    }
}

/// task list: the status filter's vocabulary and the backlog view.
fn list(
    inputs: &crate::inputs::Inputs,
    rest: &[Vec<u8>],
    wait: Duration,
    sink: &mut Output,
) -> i32 {
    let root = &inputs.root[..];
    let Some(unit) = rest.first() else {
        line(b"task list: error: missing unit argument", sink);
        return 1;
    };
    if wire::unit_ok(b"task list", unit, sink) != 0 {
        return 1;
    }
    let mut filter: Vec<u8> = Vec::new();
    let mut json = false;
    const FLAGS: &[flags::Flag] = &[flags::value(b"status"), flags::word(b"json")];
    let mut rd = flags::Reader::new(FLAGS, &rest[1..]);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"status",
                value: Some(v),
                ..
            }) => filter = v.to_vec(),
            Ok(flags::Item::Short(b"-s")) => {
                if let Some(v) = rd.raw() {
                    filter = v.to_vec();
                }
            }
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => json = true,
            Ok(flags::Item::Short(s)) => return unknown(b"task list", s, sink),
            Ok(flags::Item::Word(w)) => return unknown(b"task list", w, sink),
            Ok(flags::Item::Flag { raw, .. }) => return unknown(b"task list", raw, sink),
            Err(raw) => return unknown(b"task list", raw, sink),
        }
    }
    let canon: &[u8] = match filter.as_slice() {
        b"" | b"all" | b"ALL" => b"all",
        b"todo" | b"TODO" => b"TODO",
        b"progress" | b"in_progress" | b"IN_PROGRESS" => b"IN_PROGRESS",
        b"done" | b"DONE" => b"DONE",
        _ => {
            line(
                &cat(&[
                    b"task list: error: unknown status '",
                    &filter,
                    b"' (todo, progress, done, all) (ERR_INVALID_ARGUMENT)",
                ]),
                sink,
            );
            return 1;
        }
    };
    if let Some(rc) = write_wire::scratch(root, sink) {
        return rc;
    }
    let job = Job::List(List {
        caller: Caller::default(),
        unit: unit.clone(),
        status: canon.to_vec(),
    });
    carry(inputs, &job, json, None, Some(b"task_list"), wait, sink)
}

/// The eight task verbs' answer from the core and the loop, for a caller that renders it itself
/// (the unit get verb's task address): the answer's wire bytes with today's newline, or the
/// refusal the app prints.
pub(crate) fn call(inputs: &crate::inputs::Inputs, job: &Job, wait: Duration) -> wire::Answer {
    // today's in-process record call armed the signal cleanup for every function, reads included,
    // so this path ends a TERM through the handler (the loop's held-turn cleanup, empty on a
    // read) with 128 plus the signal, never by the signal itself
    crate::signals::arm();
    let ran = run_job(inputs, job, wait);
    wire::Answer {
        rc: ran.rc,
        out: ran.out,
        err: ran.err,
    }
}

/// One verb's run: the loop answers the job, and this file turns what it left into the app's
/// answer body, its hook rule, its notice, and its exit class.
fn carry(
    inputs: &crate::inputs::Inputs,
    job: &Job,
    json: bool,
    text: Option<&[u8]>,
    view: Option<&[u8]>,
    wait: Duration,
    sink: &mut Output,
) -> i32 {
    let ran = run_job(inputs, job, wait);
    if !ran.landed {
        sink.err(&ran.err);
        return ran.rc;
    }
    let body: Vec<u8> = if json {
        ran.out
    } else if let Some(name) = view {
        let inp = views::Inputs {
            view: name.to_vec(),
            ..views::Inputs::default()
        };
        match wire::view(&ran.out, &inp, sink) {
            Ok(rendered) => rendered.out,
            Err(rc) => return rc,
        }
    } else {
        text.unwrap_or_default().to_vec()
    };
    out(&body, sink);
    // the answer is out; the hooks are told now, though the landing gave the turn back before it
    // returned, so today's order holds: answer, hook output, the rule, the notice
    let d = crate::listing::Drawer {
        dir: inputs.drawer.clone(),
        root: inputs.root.clone(),
    };
    let told = crate::hooks::tell_in_process(&d, &ran.tells, sink);
    if told.iter().any(|h| !h.told) {
        // the record's rule: a block hook after its landing keeps the answer and the write, ends
        // the command rc 1 with this line, and the notice is not relayed
        line(b"ERROR: task-landing point failed (block hook)", sink);
        return 1;
    }
    sink.err(&ran.err);
    0
}

/// What one run left, before the app's text: the answer body (never empty when landed), the
/// notice or refusal line, the exit class, whether the batch landed, and the hook points the app
/// tells after its answer.
struct Ran {
    rc: i32,
    out: Vec<u8>,
    err: Vec<u8>,
    landed: bool,
    tells: Vec<HookTell>,
}

/// The loop's run turned into the app's facts.
fn run_job(inputs: &crate::inputs::Inputs, job: &Job, wait: Duration) -> Ran {
    let store = Store::open(&inputs.opened, &inputs.edge, b"unit");
    let bin = inputs.ctx_bin.clone();
    let outcome = Loop::new(store, inputs.who, bin, wait).run(job);
    match outcome {
        Outcome::Answered {
            answer,
            landing,
            tells,
        } => {
            let mut out = answer.wire();
            out.push(b'\n');
            Ran {
                rc: 0,
                out,
                err: notice(landing.notice),
                landed: true,
                tells,
            }
        }
        Outcome::Refused(r) => Ran {
            rc: refusal::exit_class(&r),
            out: Vec::new(),
            err: refusal::line(&r, Form::Line),
            landed: false,
            tells: Vec::new(),
        },
        Outcome::LandingRefused { refusal, .. } => Ran {
            rc: refusal::exit_class(&refusal),
            out: Vec::new(),
            err: refusal::line(&refusal, Form::Line),
            landed: false,
            tells: Vec::new(),
        },
        Outcome::TurnFailed(f) => {
            let label = job.function().name().to_vec();
            let msg = f.stderr.strip_prefix(b"unit: error: ").unwrap_or(&f.stderr);
            Ran {
                rc: f.rc,
                out: Vec::new(),
                err: cat(&[&label, b": error: ", msg]),
                landed: false,
                tells: Vec::new(),
            }
        }
        // the eight verbs ask for nothing this build refuses to carry out, and a landed plan
        // always brings its answer; a run that answers otherwise is a contract breach, not a
        // user's refusal
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => Ran {
            rc: 2,
            out: Vec::new(),
            err: b"task: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)\n"
                .to_vec(),
            landed: false,
            tells: Vec::new(),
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

/// The payload's field checks in today's order: the first field makes the verb's scratch, and
/// every value is refused before the hand-in when it is not UTF-8.
struct Fields<'a> {
    root: &'a [u8],
    started: bool,
}

impl<'a> Fields<'a> {
    fn new(root: &'a [u8]) -> Fields<'a> {
        Fields {
            root,
            started: false,
        }
    }

    fn touch(&mut self, sink: &mut Output) -> Option<i32> {
        if !self.started {
            self.started = true;
            return write_wire::scratch(self.root, sink);
        }
        None
    }

    fn kv(&mut self, key: &[u8], value: &[u8], sink: &mut Output) -> Option<i32> {
        if let Some(rc) = self.touch(sink) {
            return Some(rc);
        }
        if !wire::utf8_ok(value) {
            line(
                &cat(&[
                    b"task: error: ",
                    key,
                    b" is not valid UTF-8 (ERR_INVALID_ARGUMENT)",
                ]),
                sink,
            );
            return Some(1);
        }
        None
    }

    fn list(&mut self, key: &[u8], values: &[Vec<u8>], sink: &mut Output) -> Option<i32> {
        if let Some(rc) = self.kv(
            &cat(&[key, b".count"]),
            values.len().to_string().as_bytes(),
            sink,
        ) {
            return Some(rc);
        }
        for (i, v) in values.iter().enumerate() {
            if let Some(rc) = self.kv(&cat(&[key, b".", (i + 1).to_string().as_bytes()]), v, sink) {
                return Some(rc);
            }
        }
        None
    }
}

/// refs_check: the app's own shape and suggestion check per value, before the hand-in; the
/// target's existence is the loop's address walk after it, as today.
fn refs_check(
    inputs: &crate::inputs::Inputs,
    label: &[u8],
    unit: &[u8],
    refs: &[Vec<u8>],
    sink: &mut Output,
) -> Option<i32> {
    for r in refs {
        if let Some(rc) = refs_wire::ok(inputs, label, r, unit, sink) {
            return Some(rc);
        }
    }
    None
}

/// vb_refs_split: the elements of a REFS value, one bracket dropped at either end after the blanks
/// round it, commas and blanks separating.
fn refs_split(value: &[u8]) -> Vec<Vec<u8>> {
    let mut s = value;
    let lead = s.iter().take_while(|&&c| c == b' ' || c == b'\t').count();
    if s.get(lead) == Some(&b'[') {
        s = &s[lead + 1..];
    }
    let tail = s
        .iter()
        .rev()
        .take_while(|&&c| c == b' ' || c == b'\t')
        .count();
    if tail < s.len() && s[s.len() - tail - 1] == b']' {
        s = &s[..s.len() - tail - 1];
    }
    s.split(|&c| c == b',' || c == b' ' || c == b'\t')
        .filter(|e| !e.is_empty())
        .map(|e| e.to_vec())
        .collect()
}

// ---------------------------------------------------------------- record-drawer quiet aliases

fn alias_dispatch(
    inputs: &crate::inputs::Inputs,
    sub: &[u8],
    rest: &[Vec<u8>],
    sink: &mut Output,
) -> i32 {
    match sub {
        b"add" | b"update" => alias_field(inputs, sub, rest, sink),
        b"start" | b"complete" | b"reopen" | b"drop" | b"show" => {
            alias_status(inputs, sub, rest, sink)
        }
        b"list" => alias_list(inputs, rest, sink),
        _ => 1,
    }
}

struct AliasFields {
    unit: Vec<u8>,
    slug: Vec<u8>,
    objective: Vec<u8>,
    has_objective: bool,
    desc: Vec<u8>,
    criteria: Vec<u8>,
    details: Vec<u8>,
    refs: Vec<u8>,
    has_refs: bool,
    json: bool,
}

fn alias_parse_fields(sub: &[u8], rest: &[Vec<u8>], sink: &mut Output) -> Result<AliasFields, i32> {
    let label = cat(&[b"task ", sub]);
    let Some(unit) = rest.first() else {
        line(&cat(&[&label, b": error: missing unit argument"]), sink);
        return Err(1);
    };
    if unit.first() == Some(&b'-') {
        return Err(unknown(&label, &alias::flag_name(unit), sink));
    }
    if wire::unit_ok(&label, unit, sink) != 0 {
        return Err(1);
    }
    let mut i = 1;
    let mut slug: Vec<u8> = Vec::new();
    if let Some(s) = rest.get(i).filter(|s| s.first() != Some(&b'-')) {
        slug = s.clone();
        i += 1;
    }
    let mut f = AliasFields {
        unit: unit.clone(),
        slug,
        objective: Vec::new(),
        has_objective: false,
        desc: Vec::new(),
        criteria: Vec::new(),
        details: Vec::new(),
        refs: Vec::new(),
        has_refs: false,
        json: false,
    };
    const FLAGS: &[flags::Flag] = &[
        flags::value(b"objective"),
        flags::value(b"desc"),
        flags::value(b"description"),
        flags::value(b"criteria"),
        flags::value(b"details"),
        flags::value(b"refs"),
        flags::word(b"json"),
    ];
    let mut rd = flags::Reader::new(FLAGS, &rest[i..]);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"objective",
                value: Some(v),
                ..
            }) => {
                f.objective = v.to_vec();
                f.has_objective = true;
            }
            Ok(flags::Item::Short(b"-o")) => {
                if let Some(v) = rd.raw() {
                    f.objective = v.to_vec();
                    f.has_objective = true;
                }
            }
            Ok(flags::Item::Flag {
                name: b"desc" | b"description",
                value: Some(v),
                ..
            }) => f.desc = v.to_vec(),
            Ok(flags::Item::Short(b"-d")) => {
                if let Some(v) = rd.raw() {
                    f.desc = v.to_vec();
                }
            }
            Ok(flags::Item::Flag {
                name: b"criteria",
                value: Some(v),
                ..
            }) => f.criteria = v.to_vec(),
            Ok(flags::Item::Short(b"-c")) => {
                if let Some(v) = rd.raw() {
                    f.criteria = v.to_vec();
                }
            }
            Ok(flags::Item::Flag {
                name: b"details",
                value: Some(v),
                ..
            }) => f.details = v.to_vec(),
            Ok(flags::Item::Flag {
                name: b"refs",
                value: Some(v),
                ..
            }) => {
                f.refs = v.to_vec();
                f.has_refs = true;
            }
            Ok(flags::Item::Short(b"-r")) => {
                if let Some(v) = rd.raw() {
                    f.refs = v.to_vec();
                    f.has_refs = true;
                }
            }
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => f.json = true,
            Ok(flags::Item::Short(s)) => return Err(unknown(&label, s, sink)),
            Ok(flags::Item::Word(w)) => return Err(unknown(&label, w, sink)),
            Ok(flags::Item::Flag { raw, .. }) => return Err(unknown(&label, raw, sink)),
            Err(raw) => return Err(unknown(&label, raw, sink)),
        }
    }
    if f.slug.is_empty() {
        line(&cat(&[&label, b": error: missing task slug"]), sink);
        return Err(1);
    }
    if !wire::slug_ok(&f.slug) {
        line(&cat(&[
            b"task: error: malformed task slug '",
            &f.slug,
            b"' (letters, digits, underscore, dash; starts alphanumeric) (ERR_INVALID_ARGUMENT)",
        ]), sink);
        return Err(1);
    }
    Ok(f)
}

fn alias_field(
    inputs: &crate::inputs::Inputs,
    sub: &[u8],
    rest: &[Vec<u8>],
    sink: &mut Output,
) -> i32 {
    let f = match alias_parse_fields(sub, rest, sink) {
        Ok(f) => f,
        Err(rc) => return rc,
    };
    let key = cat(&[&f.unit, b"/scope/", &f.slug]);
    if sub == b"add" {
        if f.objective.is_empty() {
            line(
                b"task add: error: missing required --objective parameter",
                sink,
            );
            return 1;
        }
        let mut begin_flags = vec![alias::value_flag(b"objective", &f.objective)];
        if !f.criteria.is_empty() {
            begin_flags.push(alias::value_flag(b"criteria", &f.criteria));
        }
        for r in refs_split(&f.refs) {
            begin_flags.push(alias::value_flag(b"ref", &r));
        }
        let mut acts: Vec<ctx_core::job::JoinedAct> = vec![ctx_core::job::JoinedAct {
            kind: ctx_core::job::JoinedKind::ScopeBegin,
            flags: begin_flags.clone(),
        }];
        if !f.desc.is_empty() {
            acts.push(joined_update_act(b"description", &f.desc));
        }
        if !f.details.is_empty() {
            acts.push(joined_update_act(b"details", &f.details));
        }
        let render = || {
            let rec = alias::read_record(inputs, &key).unwrap_or_default();
            alias::task_answer_json(&f.unit, &f.slug, &rec, false)
        };
        if acts.len() == 1 {
            let job = Job::RecordScopeBegin(alias::job(
                inputs,
                vec![f.unit.clone(), f.slug.clone()],
                begin_flags,
                false,
            ));
            return if f.json {
                alias::run_json(inputs, &job, render, sink)
            } else {
                alias::run(inputs, &job, sink)
            };
        }
        let base = alias::job(
            inputs,
            vec![f.unit.clone(), f.slug.clone()],
            Vec::new(),
            false,
        );
        let job = Job::RecordScopeJoin(ctx_core::job::JoinedRecordJob { job: base, acts });
        return if f.json {
            alias::run_joined_json(inputs, &job, render, sink)
        } else {
            alias::run_joined(inputs, &job, sink)
        };
    }
    let mut parts: Vec<(&[u8], Vec<u8>)> = Vec::new();
    if f.has_objective && !f.objective.is_empty() {
        parts.push((b"objective", f.objective.clone()));
    }
    if !f.desc.is_empty() {
        parts.push((b"description", f.desc.clone()));
    }
    if !f.criteria.is_empty() {
        parts.push((b"criteria", f.criteria.clone()));
    }
    if !f.details.is_empty() {
        parts.push((b"details", f.details.clone()));
    }
    if f.has_refs {
        let split = refs_split(&f.refs);
        let value: Vec<u8> = if split.is_empty() {
            b"none".to_vec()
        } else {
            split.join(&b","[..])
        };
        parts.push((b"refs", value));
    }
    if parts.is_empty() {
        line(b"task update: error: no field to update (give --objective, --desc, --criteria, --details, or --refs) (ERR_INVALID_ARGUMENT)", sink);
        return 1;
    }
    let render = || {
        let rec = alias::read_record(inputs, &key).unwrap_or_default();
        alias::task_answer_json(&f.unit, &f.slug, &rec, false)
    };
    if parts.len() == 1 {
        let (part, value) = &parts[0];
        let job = scope_update_job(inputs, &f.unit, &f.slug, part, value);
        return if f.json {
            alias::run_json(inputs, &job, render, sink)
        } else {
            alias::run(inputs, &job, sink)
        };
    }
    let acts: Vec<ctx_core::job::JoinedAct> = parts
        .iter()
        .map(|(part, value)| joined_update_act(part, value))
        .collect();
    let base = alias::job(
        inputs,
        vec![f.unit.clone(), f.slug.clone()],
        Vec::new(),
        false,
    );
    let job = Job::RecordScopeJoin(ctx_core::job::JoinedRecordJob { job: base, acts });
    if f.json {
        alias::run_joined_json(inputs, &job, render, sink)
    } else {
        alias::run_joined(inputs, &job, sink)
    }
}

fn joined_update_act(part: &[u8], value: &[u8]) -> ctx_core::job::JoinedAct {
    ctx_core::job::JoinedAct {
        kind: ctx_core::job::JoinedKind::ScopeUpdate,
        flags: vec![
            alias::value_flag(b"part", part),
            alias::value_flag(b"set", value),
            alias::not_said_flag(),
        ],
    }
}

fn scope_update_job(
    inputs: &crate::inputs::Inputs,
    unit: &[u8],
    slug: &[u8],
    part: &[u8],
    value: &[u8],
) -> Job {
    let flags = vec![
        alias::value_flag(b"part", part),
        alias::value_flag(b"set", value),
        alias::not_said_flag(),
    ];
    Job::RecordScopeUpdate(alias::job(
        inputs,
        vec![unit.to_vec(), slug.to_vec()],
        flags,
        false,
    ))
}

fn alias_status(
    inputs: &crate::inputs::Inputs,
    sub: &[u8],
    rest: &[Vec<u8>],
    sink: &mut Output,
) -> i32 {
    let label = cat(&[b"task ", sub]);
    let Some(unit) = rest.first() else {
        line(&cat(&[&label, b": error: missing unit argument"]), sink);
        return 1;
    };
    if unit.first() == Some(&b'-') {
        return unknown(&label, &alias::flag_name(unit), sink);
    }
    if wire::unit_ok(&label, unit, sink) != 0 {
        return 1;
    }
    let Some(slug) = rest.get(1) else {
        line(&cat(&[&label, b": error: missing task slug"]), sink);
        return 1;
    };
    if slug.first() == Some(&b'-') {
        return unknown(&label, &alias::flag_name(slug), sink);
    }
    let mut evidence: Vec<u8> = Vec::new();
    let mut reason: Vec<u8> = Vec::new();
    let mut has_reason = false;
    let mut json = false;
    let mut npos = 0;
    const FLAGS: &[flags::Flag] = &[
        flags::value(b"evidence"),
        flags::value(b"reason"),
        flags::word(b"json"),
    ];
    let mut rd = flags::Reader::new(FLAGS, &rest[2..]);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"evidence",
                value: Some(v),
                ..
            }) if sub == b"complete" => evidence = v.to_vec(),
            Ok(flags::Item::Short(b"-e")) if sub == b"complete" => {
                if let Some(v) = rd.raw() {
                    evidence = v.to_vec();
                }
            }
            Ok(flags::Item::Flag {
                name: b"reason",
                value: Some(v),
                ..
            }) if sub == b"drop" => {
                reason = v.to_vec();
                has_reason = true;
            }
            Ok(flags::Item::Short(b"-r")) if sub == b"drop" => {
                if let Some(v) = rd.raw() {
                    reason = v.to_vec();
                    has_reason = true;
                }
            }
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => json = true,
            Ok(flags::Item::Short(s)) => return unknown(&label, s, sink),
            Ok(flags::Item::Word(w)) if sub == b"complete" || sub == b"drop" => {
                npos += 1;
                if npos != 1 {
                    return unknown(&label, w, sink);
                }
                if sub == b"complete" {
                    if evidence.is_empty() {
                        evidence = w.to_vec();
                    }
                } else if !w.is_empty() {
                    reason = w.to_vec();
                    has_reason = true;
                }
            }
            Ok(flags::Item::Word(w)) => return unknown(&label, w, sink),
            Ok(flags::Item::Flag { raw, .. }) => return unknown(&label, raw, sink),
            Err(raw) => return unknown(&label, raw, sink),
        }
    }
    if !wire::slug_ok(slug) {
        line(&cat(&[
            b"task: error: malformed task slug '",
            slug,
            b"' (letters, digits, underscore, dash; starts alphanumeric) (ERR_INVALID_ARGUMENT)",
        ]), sink);
        return 1;
    }
    let key = cat(&[unit, b"/scope/", slug]);
    let task_item_json = || {
        let rec = alias::read_record(inputs, &key).unwrap_or_default();
        alias::task_answer_json(unit, slug, &rec, true)
    };
    match sub {
        b"start" => {
            let job = Job::RecordScopeTurnTo(alias::job(
                inputs,
                vec![unit.clone(), slug.clone()],
                Vec::new(),
                false,
            ));
            if json {
                alias::run_json(inputs, &job, task_item_json, sink)
            } else {
                alias::run(inputs, &job, sink)
            }
        }
        b"show" => {
            // The old path form `<unit>/task/<slug>` is accepted as an alias of the scope address.
            let address = cat(&[unit, b"/task/", slug]);
            let flags = if json {
                vec![alias::word_flag(b"json")]
            } else {
                Vec::new()
            };
            let job = Job::RecordGet(alias::job(inputs, vec![address], flags, json));
            alias::run(inputs, &job, sink)
        }
        b"complete" => {
            if evidence.is_empty() {
                line(
                    b"task complete: error: missing required --evidence parameter",
                    sink,
                );
                return 1;
            }
            let flags = vec![
                alias::value_flag(b"outcome", &evidence),
                alias::not_said_flag(),
            ];
            let job = Job::RecordScopeConclude(alias::job(
                inputs,
                vec![unit.clone(), slug.clone()],
                flags,
                false,
            ));
            let render = || {
                let rec = alias::read_record(inputs, &key).unwrap_or_default();
                alias::task_complete_json(unit, slug, &rec, &inputs.date)
            };
            if json {
                alias::run_json(inputs, &job, render, sink)
            } else {
                alias::run(inputs, &job, sink)
            }
        }
        b"reopen" => {
            let status = alias::scope_status(inputs, unit, slug);
            if status.as_deref() == Some(b"in_hand") {
                let job = Job::RecordScopePark(alias::job(
                    inputs,
                    vec![unit.clone(), slug.clone()],
                    Vec::new(),
                    false,
                ));
                if json {
                    alias::run_json(inputs, &job, task_item_json, sink)
                } else {
                    alias::run(inputs, &job, sink)
                }
            } else {
                let job = Job::RecordScopeReopen(alias::job(
                    inputs,
                    vec![unit.clone(), slug.clone()],
                    vec![alias::not_said_flag()],
                    false,
                ));
                if json {
                    alias::run_json(inputs, &job, task_item_json, sink)
                } else {
                    alias::run(inputs, &job, sink)
                }
            }
        }
        _ => {
            let mut flags = Vec::new();
            if has_reason && !reason.is_empty() {
                flags.push(alias::value_flag(b"why", &reason));
            } else {
                flags.push(alias::not_said_flag());
            }
            let job = Job::RecordScopeDrop(alias::job(
                inputs,
                vec![unit.clone(), slug.clone()],
                flags,
                false,
            ));
            let render = || {
                let rec = alias::read_record(inputs, &key).unwrap_or_default();
                alias::task_drop_json(unit, slug, &rec, &inputs.date)
            };
            if json {
                alias::run_json(inputs, &job, render, sink)
            } else {
                alias::run(inputs, &job, sink)
            }
        }
    }
}

fn alias_list(inputs: &crate::inputs::Inputs, rest: &[Vec<u8>], sink: &mut Output) -> i32 {
    let Some(unit) = rest.first() else {
        line(b"task list: error: missing unit argument", sink);
        return 1;
    };
    if unit.first() == Some(&b'-') {
        return unknown(b"task list", &alias::flag_name(unit), sink);
    }
    if wire::unit_ok(b"task list", unit, sink) != 0 {
        return 1;
    }
    let mut filter: Vec<u8> = Vec::new();
    let mut json = false;
    const FLAGS: &[flags::Flag] = &[flags::value(b"status"), flags::word(b"json")];
    let mut rd = flags::Reader::new(FLAGS, &rest[1..]);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"status",
                value: Some(v),
                ..
            }) => filter = v.to_vec(),
            Ok(flags::Item::Short(b"-s")) => {
                if let Some(v) = rd.raw() {
                    filter = v.to_vec();
                }
            }
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => json = true,
            Ok(flags::Item::Short(s)) => return unknown(b"task list", s, sink),
            Ok(flags::Item::Word(w)) => return unknown(b"task list", w, sink),
            Ok(flags::Item::Flag { raw, .. }) => return unknown(b"task list", raw, sink),
            Err(raw) => return unknown(b"task list", raw, sink),
        }
    }
    let canon: &[u8] = match filter.as_slice() {
        b"" | b"all" | b"ALL" => b"all",
        b"todo" | b"TODO" => b"todo",
        b"progress" | b"in_progress" | b"IN_PROGRESS" => b"progress",
        b"done" | b"DONE" => b"done",
        _ => {
            line(
                &cat(&[
                    b"task list: error: unknown status '",
                    &filter,
                    b"' (todo, progress, done, all) (ERR_INVALID_ARGUMENT)",
                ]),
                sink,
            );
            return 1;
        }
    };
    if json {
        let (body, _) = match alias::load_or_print(inputs, unit, true, sink) {
            Ok(v) => v,
            Err(rc) => return rc,
        };
        let items = alias::scopes_json(&body, canon);
        let mut payload = b"{\"unit\":\"".to_vec();
        payload.extend_from_slice(unit);
        payload.extend_from_slice(b"\",\"scopes\":[");
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                payload.push(b',');
            }
            payload.extend_from_slice(item);
        }
        payload.extend_from_slice(b"]}\n");
        out(&payload, sink);
        return 0;
    }
    let (body, _) = match alias::load_or_print(inputs, unit, false, sink) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let sections: &[&[u8]] = match canon {
        b"todo" => &[b"waiting"],
        b"progress" => &[b"in_hand"],
        b"done" => &[b"concluded"],
        _ => &[b"in_hand", b"waiting", b"concluded"],
    };
    let mut lines = alias::tagged_section_lines(&body, sections);
    if canon == b"done" {
        lines.retain(|l| l.starts_with(b"  [concluded] "));
    }
    out(&alias::join_lines(&lines), sink);
    0
}

#[cfg(test)]
mod tests {
    use super::refs_split;

    #[test]
    fn the_refs_split_reads_todays_forms() {
        assert_eq!(
            refs_split(b"a b,c"),
            vec![b"a".to_vec(), b"b".to_vec(), b"c".to_vec()]
        );
        assert_eq!(refs_split(b" [a, b] "), vec![b"a".to_vec(), b"b".to_vec()]);
        assert!(refs_split(b"").is_empty());
    }
}
