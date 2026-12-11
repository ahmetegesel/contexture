//! ctx unit task: the backlog's eight verbs, each with its argument wire, its refusals, the
//! receipt its write lands, and the task-landing point's hooks. The app parses the flags and
//! hands the job in, the pure core decides, the shared loop fetches, takes the turn, lands, and
//! gives the turn back, the core answers with data, and this file makes today's text, tells the
//! task-landing hooks through the loop's telling after that text, and chooses the exit code.

use std::io::Write;

use ctx_core::contract::{HookTell, Notice, Refusal};
use ctx_core::job::{Add, Caller, Complete, Drop, Job, List, Move, Refs, Show, Update};
use ctx_loop::hooks;
use ctx_loop::store::Store;
use ctx_loop::{Loop, Outcome};
use ctx_record::views;
use ctx_storage::flags;

use super::refs_wire;
use super::wire::{self, cat, line, out, unknown};
use super::write_wire;

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let Some(sub) = args.first() else {
        return wire::usage(&[
            b"usage: ctx unit task <subcommand> <unit> [args...]",
            b"subcommands: add, update, start, complete, reopen, drop, list, show",
        ]);
    };
    let rest = &args[1..];
    // the moved path owns the signal cleanup: the loop registers the turn it holds and this
    // handler removes it before the process ends by the signal, as the record engine's Work did
    crate::signals::arm();
    match sub.as_slice() {
        b"add" | b"update" => field(inputs, sub, rest),
        b"start" | b"complete" | b"reopen" | b"drop" | b"show" => status(inputs, sub, rest),
        b"list" => list(inputs, rest),
        // dispatch refuses an unknown word first, so only a dash first argument reaches this
        // arm: it is no subcommand slot, and the shell answered it with this line
        other if other.first() == Some(&b'-') => {
            line(&cat(&[b"task: error: unknown subcommand '", other, b"' (add, update, start, complete, reopen, drop, list, show) (ERR_INVALID_ARGUMENT)"]));
            1
        }
        _ => 1,
    }
}

/// task add, task update: the declared fields, an update's no-field refusal, and the landing hooks.
fn field(inputs: &crate::inputs::Inputs, sub: &[u8], rest: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let label = cat(&[b"task ", sub]);
    let Some(unit) = rest.first() else {
        line(&cat(&[&label, b": error: missing unit argument"]));
        return 1;
    };
    if wire::unit_ok(&label, unit) != 0 {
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
            Ok(flags::Item::Short(s)) => return unknown(&label, s),
            Ok(flags::Item::Word(w)) => return unknown(&label, w),
            Ok(flags::Item::Flag { raw, .. }) => return unknown(&label, raw),
            Err(raw) => return unknown(&label, raw),
        }
    }
    if slug.is_empty() {
        line(&cat(&[&label, b": error: missing task slug"]));
        return 1;
    }
    if !wire::slug_ok(&slug) {
        line(&cat(&[
            b"task: error: malformed task slug '",
            &slug,
            b"' (letters, digits, underscore, dash; starts alphanumeric) (ERR_INVALID_ARGUMENT)",
        ]));
        return 1;
    }
    if sub == b"add" && objective.is_empty() {
        line(b"task add: error: missing required --objective parameter");
        return 1;
    }
    for v in [&objective, &desc, &criteria, &details, &refs] {
        if v.contains(&b'\r') {
            line(b"ERROR: embedded carriage return in a field value (the dialect is LF)");
            return 1;
        }
    }
    if let Some(rc) = write_wire::no_nl(b"--objective", &objective)
        .or_else(|| write_wire::no_nl(b"--refs", &refs))
    {
        return rc;
    }
    let mut fields = Fields::new(root);
    if sub == b"add" {
        if let Some(rc) = fields.kv(b"objective", &objective) {
            return rc;
        }
        for (k, v) in [
            (b"desc".as_slice(), &desc),
            (b"criteria", &criteria),
            (b"details", &details),
        ] {
            if !v.is_empty() {
                if let Some(rc) = fields.kv(k, v) {
                    return rc;
                }
            }
        }
        let split = refs_split(&refs);
        if let Some(rc) = refs_check(root, &label, unit, &split) {
            return rc;
        }
        if let Some(rc) = fields.list(b"refs", &split) {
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
        return carry(inputs, &job, json, Some(&text), None);
    }
    let mut nfield = 0;
    if has_objective && !objective.is_empty() {
        if let Some(rc) = fields.kv(b"objective", &objective) {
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
            if let Some(rc) = fields.kv(k, v) {
                return rc;
            }
            nfield = 1;
        }
    }
    let split = refs_split(&refs);
    if has_refs {
        if let Some(rc) = refs_check(root, &label, unit, &split) {
            return rc;
        }
        if let Some(rc) = fields.list(b"refs", &split) {
            return rc;
        }
        nfield = 1;
    }
    if nfield == 0 {
        line(b"task update: error: no field to update (give --objective, --desc, --criteria, --details, or --refs) (ERR_INVALID_ARGUMENT)");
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
    carry(inputs, &job, json, Some(&text), None)
}

/// task start, complete, reopen, drop, show: one status move per verb, its receipt, and its hook.
fn status(inputs: &crate::inputs::Inputs, sub: &[u8], rest: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let label = cat(&[b"task ", sub]);
    let Some(unit) = rest.first() else {
        line(&cat(&[&label, b": error: missing unit argument"]));
        return 1;
    };
    if wire::unit_ok(&label, unit) != 0 {
        return 1;
    }
    let Some(slug) = rest.get(1) else {
        line(&cat(&[&label, b": error: missing task slug"]));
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
            Ok(flags::Item::Short(s)) => return unknown(&label, s),
            Ok(flags::Item::Word(w)) if sub == b"complete" || sub == b"drop" => {
                npos += 1;
                if npos != 1 {
                    return unknown(&label, w);
                }
                if sub == b"complete" {
                    if evidence.is_empty() {
                        evidence = w.to_vec();
                    }
                } else if !w.is_empty() {
                    reason = w.to_vec();
                }
            }
            Ok(flags::Item::Word(w)) => return unknown(&label, w),
            Ok(flags::Item::Flag { raw, .. }) => return unknown(&label, raw),
            Err(raw) => return unknown(&label, raw),
        }
    }
    if !wire::slug_ok(slug) {
        line(&cat(&[
            b"task: error: malformed task slug '",
            slug,
            b"' (letters, digits, underscore, dash; starts alphanumeric) (ERR_INVALID_ARGUMENT)",
        ]));
        return 1;
    }
    match sub {
        b"start" | b"reopen" => {
            if let Some(rc) = write_wire::scratch(root) {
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
            carry(inputs, &job, json, Some(&text), None)
        }
        b"show" => {
            if let Some(rc) = write_wire::scratch(root) {
                return rc;
            }
            let job = Job::Show(Show {
                caller: Caller::default(),
                unit: unit.clone(),
                slug: slug.clone(),
            });
            carry(inputs, &job, json, None, Some(b"task_show"))
        }
        b"complete" => {
            if evidence.is_empty() {
                line(b"task complete: error: missing required --evidence parameter");
                return 1;
            }
            if evidence.contains(&b'\r') {
                line(b"ERROR: embedded carriage return in a field value (the dialect is LF)");
                return 1;
            }
            if let Some(rc) = write_wire::no_nl(b"--evidence", &evidence) {
                return rc;
            }
            let mut fields = Fields::new(root);
            if let Some(rc) = fields.kv(b"evidence", &evidence) {
                return rc;
            }
            if let Some(rc) = fields.kv(b"date", &inputs.date) {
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
            carry(inputs, &job, json, Some(&text), None)
        }
        _ => {
            if reason.contains(&b'\r') {
                line(b"ERROR: embedded carriage return in a field value (the dialect is LF)");
                return 1;
            }
            if let Some(rc) = write_wire::no_nl(b"--reason", &reason) {
                return rc;
            }
            let mut fields = Fields::new(root);
            if let Some(rc) = fields.kv(b"reason", &reason) {
                return rc;
            }
            if let Some(rc) = fields.kv(b"date", &inputs.date) {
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
            carry(inputs, &job, json, Some(&text), None)
        }
    }
}

/// task list: the status filter's vocabulary and the backlog view.
fn list(inputs: &crate::inputs::Inputs, rest: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let Some(unit) = rest.first() else {
        line(b"task list: error: missing unit argument");
        return 1;
    };
    if wire::unit_ok(b"task list", unit) != 0 {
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
            Ok(flags::Item::Short(s)) => return unknown(b"task list", s),
            Ok(flags::Item::Word(w)) => return unknown(b"task list", w),
            Ok(flags::Item::Flag { raw, .. }) => return unknown(b"task list", raw),
            Err(raw) => return unknown(b"task list", raw),
        }
    }
    let canon: &[u8] = match filter.as_slice() {
        b"" | b"all" | b"ALL" => b"all",
        b"todo" | b"TODO" => b"TODO",
        b"progress" | b"in_progress" | b"IN_PROGRESS" => b"IN_PROGRESS",
        b"done" | b"DONE" => b"DONE",
        _ => {
            line(&cat(&[
                b"task list: error: unknown status '",
                &filter,
                b"' (todo, progress, done, all) (ERR_INVALID_ARGUMENT)",
            ]));
            return 1;
        }
    };
    if let Some(rc) = write_wire::scratch(root) {
        return rc;
    }
    let job = Job::List(List {
        caller: Caller::default(),
        unit: unit.clone(),
        status: canon.to_vec(),
    });
    carry(inputs, &job, json, None, Some(b"task_list"))
}

/// The eight task verbs' answer from the core and the loop, for a caller that renders it itself
/// (the unit get verb's task address): the answer's wire bytes with today's newline, or the
/// refusal the app prints.
pub(crate) fn call(inputs: &crate::inputs::Inputs, job: &Job) -> wire::Answer {
    // today's in-process record call armed the signal cleanup for every function, reads included,
    // so this path ends a TERM through the handler (the loop's held-turn cleanup, empty on a
    // read) with 128 plus the signal, never by the signal itself
    crate::signals::arm();
    let ran = run_job(inputs, job);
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
) -> i32 {
    let ran = run_job(inputs, job);
    if !ran.landed {
        let _ = std::io::stderr().write_all(&ran.err);
        return ran.rc;
    }
    let body: Vec<u8> = if json {
        ran.out
    } else if let Some(name) = view {
        let inp = views::Inputs {
            view: name.to_vec(),
            ..views::Inputs::default()
        };
        match wire::view(&ran.out, &inp) {
            Ok(rendered) => rendered.out,
            Err(rc) => return rc,
        }
    } else {
        text.unwrap_or_default().to_vec()
    };
    out(&body);
    // the answer is out; the hooks are told now, though the landing gave the turn back before it
    // returned, so today's order holds: answer, hook output, the rule, the notice
    let told = hooks::tell(
        &ctx_storage::drawer::engine_bin(&inputs.drawer),
        &inputs.root,
        &ran.tells,
    );
    if told.iter().any(|h| !h.told) {
        // the record's rule: a block hook after its landing keeps the answer and the write, ends
        // the command rc 1 with this line, and the notice is not relayed
        line(b"ERROR: task-landing point failed (block hook)");
        return 1;
    }
    let _ = std::io::stderr().write_all(&ran.err);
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
fn run_job(inputs: &crate::inputs::Inputs, job: &Job) -> Ran {
    let store = Store::open(&inputs.root, b"unit");
    let bin = ctx_storage::drawer::engine_bin(&inputs.drawer);
    let outcome = Loop::new(store, inputs.who, bin).run(job);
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
            rc: refusal_class(&r),
            out: Vec::new(),
            err: refusal_err(&r, job_label(job)),
            landed: false,
            tells: Vec::new(),
        },
        Outcome::LandingRefused { refusal, .. } => Ran {
            rc: landing_class(&refusal),
            out: Vec::new(),
            err: landing_line(&refusal),
            landed: false,
            tells: Vec::new(),
        },
        Outcome::TurnFailed(f) => {
            let label = job_label(job);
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

/// The record's function label a job answers, today's refusal prefix on the engine's side.
fn job_label(job: &Job) -> Vec<u8> {
    let function = match job {
        Job::Bootstrap(_) => b"session.create".as_slice(),
        Job::Add(_) => b"task.add".as_slice(),
        Job::Update(_) => b"task.update",
        Job::Start(_) => b"task.start",
        Job::Complete(_) => b"task.complete",
        Job::Reopen(_) => b"task.reopen",
        Job::Drop(_) => b"task.drop",
        Job::List(_) => b"task.list",
        Job::Show(_) => b"task.get",
    };
    function.to_vec()
}

/// A refusal's one line: a failed read is today's store_fail shape over the storage's own line,
/// its message and code kept, and every other refusal is `<label>: error: <reason> (<code>)`.
fn refusal_err(r: &Refusal, label: Vec<u8>) -> Vec<u8> {
    match &r.read {
        Some(f) => {
            store_fail(
                label,
                f.code,
                &f.line,
                b"store.get",
                b"the storage layer read failed (ERR_STORAGE_READ)",
            )
            .1
        }
        None => refusal_line(r),
    }
}

/// A refusal's exit code: a failed read ends with the storage's own code as today, and every
/// other refusal with the class its code names.
fn refusal_class(r: &Refusal) -> i32 {
    r.read
        .as_ref()
        .map_or_else(|| code_class(r.code.as_bytes()), |f| f.code)
}

/// A refusal's one line: `<label>: error: <reason> (<code>)`.
fn refusal_line(r: &Refusal) -> Vec<u8> {
    cat(&[
        &r.label.bytes(),
        b": error: ",
        &r.reason,
        b" (",
        r.code.as_bytes(),
        b")\n",
    ])
}

/// A landing refusal's one line, today's store_fail shape: the driver's message body exactly as
/// it printed it, its own trailing code included, under the verb's function label.
fn landing_line(r: &Refusal) -> Vec<u8> {
    cat(&[&r.label.bytes(), b": error: ", &r.reason, b"\n"])
}

/// The exit class of a landing refusal: the driver's own trailing code when its message carries
/// one, else the storage write class.
fn landing_class(r: &Refusal) -> i32 {
    trailing_code(&r.reason).map_or_else(|| code_class(r.code.as_bytes()), code_class)
}

/// The `(ERR_...)` code a driver's message ends with.
fn trailing_code(msg: &[u8]) -> Option<&[u8]> {
    let body = msg.strip_suffix(b")")?;
    let open = body.iter().rposition(|&c| c == b'(')?;
    if open > 0 && body[open - 1] == b' ' && body[open + 1..].starts_with(b"ERR_") {
        Some(&body[open + 1..])
    } else {
        None
    }
}

/// The exit class a code names: the storage, driver, and capability failures are 2, the rest 1.
fn code_class(code: &[u8]) -> i32 {
    if code.starts_with(b"ERR_STORAGE_")
        || code.starts_with(b"ERR_DRIVER_")
        || code.starts_with(b"ERR_CAPABILITY_")
    {
        2
    } else {
        1
    }
}

/// The record's notice after the answer, one kind today.
fn notice(n: Option<Notice>) -> Vec<u8> {
    match n {
        Some(Notice::DeprecatedRoot) => wire::DEPRECATED_WARNING.to_vec(),
        None => Vec::new(),
    }
}

/// Today's store_fail: the store call's own message, the driver resolver's line, or the fixed
/// fallback, under the function's label, with the storage's own exit code.
fn store_fail(
    label: Vec<u8>,
    rc: i32,
    stderr: &[u8],
    store_fn: &[u8],
    fallback: &[u8],
) -> (i32, Vec<u8>) {
    let mut msg: Vec<u8> = Vec::new();
    let prefix = cat(&[store_fn, b": error: "]);
    for line in stderr.split(|&c| c == b'\n') {
        if let Some(m) = line.strip_prefix(prefix.as_slice()) {
            msg = m.to_vec();
            break;
        }
    }
    if msg.is_empty() {
        if let Some(first) = stderr.split(|&c| c == b'\n').next() {
            if first.starts_with(b"driver-resolver: ") {
                msg = first.to_vec();
            }
        }
    }
    if msg.is_empty() {
        msg = fallback.to_vec();
    }
    (rc, cat(&[&label, b": error: ", &msg, b"\n"]))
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

    fn touch(&mut self) -> Option<i32> {
        if !self.started {
            self.started = true;
            return write_wire::scratch(self.root);
        }
        None
    }

    fn kv(&mut self, key: &[u8], value: &[u8]) -> Option<i32> {
        if let Some(rc) = self.touch() {
            return Some(rc);
        }
        if !wire::utf8_ok(value) {
            line(&cat(&[
                b"task: error: ",
                key,
                b" is not valid UTF-8 (ERR_INVALID_ARGUMENT)",
            ]));
            return Some(1);
        }
        None
    }

    fn list(&mut self, key: &[u8], values: &[Vec<u8>]) -> Option<i32> {
        if let Some(rc) = self.kv(&cat(&[key, b".count"]), values.len().to_string().as_bytes()) {
            return Some(rc);
        }
        for (i, v) in values.iter().enumerate() {
            if let Some(rc) = self.kv(&cat(&[key, b".", (i + 1).to_string().as_bytes()]), v) {
                return Some(rc);
            }
        }
        None
    }
}

/// refs_check: the app's own shape and suggestion check per value, before the hand-in; the
/// target's existence is the loop's address walk after it, as today.
fn refs_check(root: &[u8], label: &[u8], unit: &[u8], refs: &[Vec<u8>]) -> Option<i32> {
    for r in refs {
        if let Some(rc) = refs_wire::ok(root, label, r, unit) {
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

#[cfg(test)]
mod tests {
    use super::{code_class, refs_split, trailing_code};
    use ctx_core::contract::{Function, Label, TaskVerb};

    #[test]
    fn the_refs_split_reads_todays_forms() {
        assert_eq!(
            refs_split(b"a b,c"),
            vec![b"a".to_vec(), b"b".to_vec(), b"c".to_vec()]
        );
        assert_eq!(refs_split(b" [a, b] "), vec![b"a".to_vec(), b"b".to_vec()]);
        assert!(refs_split(b"").is_empty());
    }

    #[test]
    fn a_landing_refusals_class_reads_the_drivers_code() {
        assert_eq!(
            trailing_code(b"the key is bad (ERR_INVALID_ARGUMENT)"),
            Some(b"ERR_INVALID_ARGUMENT".as_slice())
        );
        assert_eq!(trailing_code(b"driver-resolver: gone"), None);
        assert_eq!(code_class(b"ERR_INVALID_ARGUMENT"), 1);
        assert_eq!(code_class(b"ERR_STORAGE_LOCKED"), 2);
        assert_eq!(code_class(b"ERR_CAPABILITY_UNSUPPORTED"), 2);
    }

    // the label import is used by the refusal renderer; keep the type named here so a rename in
    // the core fails this crate's build rather than its verb
    #[test]
    fn the_two_labels_read_todays_prefixes() {
        assert_eq!(Label::Verb(TaskVerb::Add).bytes(), b"task add".to_vec());
        assert_eq!(
            Label::Function(Function::TaskGet).bytes(),
            b"task.get".to_vec()
        );
    }
}
