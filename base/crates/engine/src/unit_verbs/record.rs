//! ctx unit record: an append-only journal event with its date and active anchor, its refs, its
//! closers, and a stamped write's next gate line. The app parses today's flags and makes today's
//! refusals, the pure core decides the entry and asks the rhythm's owner for the stamp's steps,
//! the shared loop fetches, takes the turn, lands, and gives it back, and this file makes today's
//! bytes: the entry line, the gate line through the second stdout handle, and the warning after
//! the gate in today's order.

use std::time::Duration;

use ctx_core::job::{Caller, Closers, Job, Record, Refs, Rhythm};
use ctx_core::model::Closer;
use ctx_loop::store::Store;
use ctx_loop::{Loop, Outcome};
use ctx_record::text::trimb as trim;

use super::alias;
use super::records_wire;
use super::refs_wire;
use super::wire::{self, cat, line, out, unknown};
use super::write_wire;
use crate::stream::Output;

const VERDICTS: &[&[u8]] = &[
    b"done",
    b"superseded",
    b"dropped",
    b"folded",
    b"harvested",
    b"discarded",
];

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    run_waiting(inputs, args, ctx_storage::LOCK_WAIT, sink)
}

/// The command line's record verb handed the wait for its turn: the product wrapper passes the
/// one constant, and a direct command line test hands in a short wait.
pub fn run_waiting(
    inputs: &crate::inputs::Inputs,
    args: &[Vec<u8>],
    wait: Duration,
    sink: &mut Output,
) -> i32 {
    let root = &inputs.root[..];
    let Some(unit) = args.first() else {
        return usage(sink);
    };
    if !wire::slug_ok(unit) {
        if unit.first() == Some(&b'-') && records_wire::record_world(inputs) {
            return unknown(b"record", &alias::flag_name(unit), sink);
        }
        return usage(sink);
    }
    if records_wire::unit_takes_records(inputs, unit) {
        return record_alias(inputs, unit, &args[1..], sink);
    }
    let mut what: Vec<u8> = Vec::new();
    let mut has_what = false;
    let mut group: Vec<u8> = Vec::new();
    let mut thread: Vec<u8> = b"none".to_vec();
    let mut rhythm: Vec<u8> = Vec::new();
    let mut knowledge = false;
    let mut slug: Vec<u8> = Vec::new();
    let mut refs: Vec<Vec<u8>> = Vec::new();
    let mut closers: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let mut vals: Vec<Vec<u8>> = Vec::new();

    let rest = &args[1..];
    let mut i = 0;
    while i < rest.len() {
        let a = rest[i].as_slice();
        let named = a.split(|&c| c == b'=').next().unwrap_or_default();
        let inline = |lead: &[u8]| a.strip_prefix(lead).map(|v| v.to_vec());
        let mut kept: Option<Vec<u8>> = None;
        match a {
            b"--what" | b"-w" => {
                what = match next_value(rest, &mut i) {
                    Some(v) => v,
                    None => return need(a, sink),
                };
                has_what = true;
                kept = Some(what.clone());
            }
            b"--group" | b"-g" => {
                group = match next_value(rest, &mut i) {
                    Some(v) => v,
                    None => return need(a, sink),
                };
                kept = Some(group.clone());
            }
            b"--thread" | b"-t" => {
                thread = match next_value(rest, &mut i) {
                    Some(v) => v,
                    None => return need(a, sink),
                };
                kept = Some(thread.clone());
            }
            b"--rhythm" => {
                rhythm = match next_value(rest, &mut i) {
                    Some(v) => v,
                    None => return need(a, sink),
                };
                kept = Some(rhythm.clone());
            }
            b"--ref" | b"-r" => {
                let v = match next_value(rest, &mut i) {
                    Some(v) => v,
                    None => return need(a, sink),
                };
                refs.push(v.clone());
                kept = Some(v);
            }
            b"--closes" => {
                let v = match next_value(rest, &mut i) {
                    Some(v) => v,
                    None => return need(a, sink),
                };
                closers.push((b"CLOSES".to_vec(), v.clone()));
                kept = Some(v);
            }
            b"--supersedes" => {
                let v = match next_value(rest, &mut i) {
                    Some(v) => v,
                    None => return need(a, sink),
                };
                closers.push((b"SUPERSEDES".to_vec(), v.clone()));
                kept = Some(v);
            }
            b"--knowledge" | b"-k" => knowledge = true,
            b"--slug" => {
                slug = match next_value(rest, &mut i) {
                    Some(v) => v,
                    None => return need(a, sink),
                };
                kept = Some(slug.clone());
            }
            _ => match named {
                b"--what" => {
                    what = inline(b"--what=").unwrap_or_default();
                    has_what = true;
                    kept = Some(what.clone());
                }
                b"--group" => {
                    group = inline(b"--group=").unwrap_or_default();
                    kept = Some(group.clone());
                }
                b"--thread" => {
                    thread = inline(b"--thread=").unwrap_or_default();
                    kept = Some(thread.clone());
                }
                b"--rhythm" => {
                    rhythm = inline(b"--rhythm=").unwrap_or_default();
                    kept = Some(rhythm.clone());
                }
                b"--ref" => {
                    let v = inline(b"--ref=").unwrap_or_default();
                    refs.push(v.clone());
                    kept = Some(v);
                }
                b"--closes" => {
                    let v = inline(b"--closes=").unwrap_or_default();
                    closers.push((b"CLOSES".to_vec(), v.clone()));
                    kept = Some(v);
                }
                b"--supersedes" => {
                    let v = inline(b"--supersedes=").unwrap_or_default();
                    closers.push((b"SUPERSEDES".to_vec(), v.clone()));
                    kept = Some(v);
                }
                b"--slug" => {
                    slug = inline(b"--slug=").unwrap_or_default();
                    kept = Some(slug.clone());
                }
                _ => return unknown(b"record", a, sink),
            },
        }
        if let Some(v) = kept {
            vals.push(v);
        }
        i += 1;
    }

    for v in &vals {
        if v.contains(&b'\r') {
            line(
                b"ERROR: embedded carriage return in a record flag value (the dialect is LF)",
                sink,
            );
            return 1;
        }
    }
    for v in &vals {
        if v.contains(&b'\n') {
            line(
                b"ERROR: embedded newline in a record flag value (one line)",
                sink,
            );
            return 1;
        }
    }
    if !has_what || what.is_empty() {
        line(
            b"record: error: missing required --what parameter (ERR_INVALID_ARGUMENT)",
            sink,
        );
        return 1;
    }
    if !group.is_empty() && !wire::slug_ok(&group) {
        line(
            &cat(&[
                b"ERROR: GROUP malformed: ",
                &group,
                b" (letters, digits, underscore, dash; starts alphanumeric)",
            ]),
            sink,
        );
        return 1;
    }
    if thread.is_empty() || thread == b"true" || thread == b"false" {
        line(
            &cat(&[
                b"ERROR: THREAD malformed: [",
                &thread,
                b"] (what the unit awaits, or none)",
            ]),
            sink,
        );
        return 1;
    }
    // today's ref shape and suggestion check runs before the record call; the core re-checks the
    // shape for a door's payload and asks each target's owner, where today's app walked them
    for r in &refs {
        if let Some(rc) = refs_wire::ok(inputs, b"record", r, unit, sink) {
            return rc;
        }
    }
    let today = &inputs.date[..];
    if !slug.is_empty() {
        if !date_slug_head(&slug) {
            slug = cat(&[today, b"-", &slug]);
        }
        if !date_slug_ok(&slug) {
            line(
                &cat(&[
                    b"ERROR: malformed entry slug: ",
                    &slug,
                    b" (a date-slug like 2026-09-17-example)",
                ]),
                sink,
            );
            return 1;
        }
    }
    let mut parsed: Vec<Closer> = Vec::new();
    for (kind, value) in &closers {
        match parse_closer(kind, value, sink) {
            Ok(c) => parsed.push(c),
            Err(rc) => return rc,
        }
    }
    // today's payload field checks, in the order the payload staged them: the first field makes
    // the verb's scratch, every value is refused before the hand-in when it is not UTF-8
    let mut fields = Fields::new(root);
    for (key, value) in [
        (b"what".as_slice(), &what),
        (b"group", &group),
        (b"thread", &thread),
        (b"rhythm", &rhythm),
    ] {
        if (key != b"group" && key != b"rhythm") || !value.is_empty() {
            if let Some(rc) = fields.kv(key, value, sink) {
                return rc;
            }
        }
    }
    let knowledge_value: &[u8] = if knowledge { b"true" } else { b"false" };
    if let Some(rc) = fields.kv(b"knowledge", knowledge_value, sink) {
        return rc;
    }
    // today's target check ran here, before the refs were staged and so before the lock; the
    // command line keeps that place and its owner cache, and the core's address question serves a
    // door's unread list
    if let Some(rc) = refs_wire::exist(inputs, b"record", &refs, sink) {
        return rc;
    }
    let ref_slices: Vec<&[u8]> = refs.iter().map(|r| r.as_slice()).collect();
    if let Some(rc) = fields.list(b"refs", &ref_slices, sink) {
        return rc;
    }
    if let Some(rc) = fields.kv(b"closers.count", parsed.len().to_string().as_bytes(), sink) {
        return rc;
    }
    for (i, c) in parsed.iter().enumerate() {
        let n = (i + 1).to_string();
        let base = |k: &[u8]| cat(&[b"closers.", n.as_bytes(), b".", k]);
        if let Some(rc) = fields.kv(&base(b"kind"), &c.kind, sink) {
            return rc;
        }
        let targets: Vec<&[u8]> = c.targets.iter().map(|t| t.as_slice()).collect();
        if let Some(rc) = fields.list(&base(b"targets"), &targets, sink) {
            return rc;
        }
        if let Some(rc) = fields.kv(
            &base(b"verdict"),
            c.verdict.as_deref().unwrap_or_default(),
            sink,
        ) {
            return rc;
        }
        if let Some(rc) = fields.kv(
            &base(b"reason"),
            c.reason.as_deref().unwrap_or_default(),
            sink,
        ) {
            return rc;
        }
    }
    if !slug.is_empty() {
        if let Some(rc) = fields.kv(b"slug", &slug, sink) {
            return rc;
        }
    }
    if let Some(rc) = fields.kv(b"date", today, sink) {
        return rc;
    }
    if let Some(rc) = fields.kv(b"epoch", &inputs.epoch, sink) {
        return rc;
    }

    let job = Job::Record(Record {
        caller: Caller::default(),
        unit: unit.clone(),
        what: Some(what),
        group: (!group.is_empty()).then_some(group),
        thread: Some(thread),
        rhythm: (!rhythm.is_empty()).then_some(Rhythm::Stamped(rhythm)),
        knowledge: Some(if knowledge {
            b"true".to_vec()
        } else {
            b"false".to_vec()
        }),
        refs: Some(Refs::Handed(refs)),
        closers: Closers::Handed(parsed),
        slug: (!slug.is_empty()).then_some(slug),
        date: Some(inputs.date.clone()),
        epoch: Some(inputs.epoch.clone()),
    });
    // the moved path owns the signal cleanup: the loop registers the turn it holds and this
    // handler removes it before the process ends by the signal, as the record engine's Work did
    crate::signals::arm();
    let store = Store::open(&inputs.opened, &inputs.edge, b"unit");
    let bin = inputs.ctx_bin.clone();
    match Loop::new(store, inputs.who, bin.clone(), wait).run(&job) {
        Outcome::Answered {
            answer, landing, ..
        } => match answer {
            ctx_core::contract::Answer::Recorded {
                ref entry,
                ref rhythm,
                ..
            } => {
                out(&cat(&[b"recorded entry: ", &entry.slug, b"\n"]), sink);
                if let Some(g) = rhythm {
                    sink.out_quiet(&gate_line(g));
                }
                sink.err(warning(landing.notice));
                0
            }
            _ => breach(sink),
        },
        Outcome::Refused(r) => {
            sink.err(&ctx_record::refusal::line(
                &r,
                ctx_record::refusal::Form::Line,
            ));
            ctx_record::refusal::exit_class(&r)
        }
        Outcome::LandingRefused { refusal, .. } => {
            sink.err(&ctx_record::refusal::line(
                &refusal,
                ctx_record::refusal::Form::Line,
            ));
            ctx_record::refusal::exit_class(&refusal)
        }
        Outcome::TurnFailed(f) => {
            let msg = f.stderr.strip_prefix(b"unit: error: ").unwrap_or(&f.stderr);
            sink.err(&cat(&[b"entry.record: error: ", msg]));
            f.rc
        }
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => breach(sink),
    }
}

/// The quiet alias on a record-shaped drawer: `ctx unit note add <unit> --what="..." --about=none`
/// with `--ref` passed through and `--rhythm` passing as the note-add act's stamp; every other old
/// flag refuses naming its new act.
fn record_alias(
    inputs: &crate::inputs::Inputs,
    unit: &[u8],
    rest: &[Vec<u8>],
    sink: &mut Output,
) -> i32 {
    let mut what: Vec<u8> = Vec::new();
    let mut has_what = false;
    let mut rhythm: Option<Vec<u8>> = None;
    let mut refs: Vec<Vec<u8>> = Vec::new();
    let mut thread_none = false;
    let mut group_ignored = false;
    let mut slug_ignored = false;
    let mut i = 0;
    let thread_gone = |sink: &mut Output| -> i32 {
        alias::refused_line(
            sink,
            &cat(&[
                b"record: --thread is gone; open a wait instead (ctx unit wait on ",
                unit,
                b" --on=<whom> --for=<what> --about=<scope>)",
            ]),
        )
    };
    while i < rest.len() {
        let a = rest[i].as_slice();
        let named = a.split(|&c| c == b'=').next().unwrap_or_default();
        let inline = |lead: &[u8]| a.strip_prefix(lead).map(<[u8]>::to_vec);
        match a {
            b"--thread" | b"-t" => {
                let Some(v) = rest.get(i + 1) else {
                    return need(a, sink);
                };
                if v.as_slice() != b"none" {
                    return thread_gone(sink);
                }
                thread_none = true;
                i += 1;
            }
            b"--closes" => {
                return alias::refused_line(
                    sink,
                    b"record: --closes is gone; let a note go or settle a finding that digests it (ctx unit note let-go, ctx unit finding settle --digests=<note|address>)",
                );
            }
            b"--group" | b"-g" => {
                if rest.get(i + 1).is_none() {
                    return need(a, sink);
                }
                group_ignored = true;
                i += 1;
            }
            b"--knowledge" | b"-k" => {
                return alias::refused_line(
                    sink,
                    b"record: --knowledge is gone; settle a finding (ctx unit finding settle)",
                );
            }
            b"--supersedes" => {
                return alias::refused_line(
                    sink,
                    b"record: --supersedes is gone; replace the finding (ctx unit finding replace)",
                );
            }
            b"--slug" => {
                if rest.get(i + 1).is_none() {
                    return need(a, sink);
                }
                slug_ignored = true;
                i += 1;
            }
            b"--what" | b"-w" => {
                let Some(v) = rest.get(i + 1) else {
                    return need(a, sink);
                };
                what = v.clone();
                has_what = true;
                i += 1;
            }
            b"--rhythm" => {
                let Some(v) = rest.get(i + 1) else {
                    return need(a, sink);
                };
                rhythm = Some(v.clone());
                i += 1;
            }
            b"--ref" | b"-r" => {
                let Some(v) = rest.get(i + 1) else {
                    return need(a, sink);
                };
                refs.push(v.clone());
                i += 1;
            }
            _ => match named {
                b"--what" => {
                    what = inline(b"--what=").unwrap_or_default();
                    has_what = true;
                }
                b"--rhythm" => rhythm = Some(inline(b"--rhythm=").unwrap_or_default()),
                b"--ref" => refs.push(inline(b"--ref=").unwrap_or_default()),
                b"--thread" => {
                    let v = inline(b"--thread=").unwrap_or_default();
                    if v != b"none" {
                        return thread_gone(sink);
                    }
                    thread_none = true;
                }
                b"--group" => group_ignored = true,
                b"--slug" => slug_ignored = true,
                b"--closes" => {
                    return alias::refused_line(
                        sink,
                        b"record: --closes is gone; let a note go or settle a finding that digests it (ctx unit note let-go, ctx unit finding settle --digests=<note|address>)",
                    );
                }
                b"--knowledge" => {
                    return alias::refused_line(
                        sink,
                        b"record: --knowledge is gone; settle a finding (ctx unit finding settle)",
                    );
                }
                b"--supersedes" => {
                    return alias::refused_line(
                        sink,
                        b"record: --supersedes is gone; replace the finding (ctx unit finding replace)",
                    );
                }
                _ => return unknown(b"record", a, sink),
            },
        }
        i += 1;
    }
    if !has_what || what.is_empty() {
        line(
            b"record: error: missing required --what parameter (ERR_INVALID_ARGUMENT)",
            sink,
        );
        return 1;
    }
    let mut flags = vec![
        alias::value_flag(b"what", &what),
        alias::value_flag(b"about", b"none"),
    ];
    for r in &refs {
        flags.push(alias::value_flag(b"ref", r));
    }
    if let Some(r) = &rhythm {
        flags.push(alias::value_flag(b"rhythm", r));
    }
    let job = Job::RecordNoteAdd(alias::job(inputs, vec![unit.to_vec()], flags, false));
    let rc = alias::run(inputs, &job, sink);
    if rc == 0 && (thread_none || group_ignored || slug_ignored) {
        let mut msg = b"accepted and not carried: ".to_vec();
        let mut first = true;
        for (present, name) in [
            (thread_none, b"--thread=none".as_slice()),
            (group_ignored, b"--group".as_slice()),
            (slug_ignored, b"--slug".as_slice()),
        ] {
            if present {
                if !first {
                    msg.extend_from_slice(b", ");
                }
                msg.extend_from_slice(name);
                first = false;
            }
        }
        msg.push(b'\n');
        out(&msg, sink);
    }
    rc
}

fn usage(sink: &mut Output) -> i32 {
    wire::usage(
        &[b"usage: ctx unit record <unit> --what=\"...\" [flags...]"],
        sink,
    )
}

/// The next argument as a flag's value.
fn next_value(rest: &[Vec<u8>], i: &mut usize) -> Option<Vec<u8>> {
    *i += 1;
    rest.get(*i).cloned()
}

fn need(flag: &[u8], sink: &mut Output) -> i32 {
    line(
        &cat(&[
            b"record: error: ",
            flag,
            b" needs a value (ERR_INVALID_ARGUMENT)",
        ]),
        sink,
    );
    1
}

/// The date-slug head the script tests before prefixing today.
fn date_slug_head(v: &[u8]) -> bool {
    v.len() >= 11
        && v[0..4].iter().all(u8::is_ascii_digit)
        && v[4] == b'-'
        && v[5..7].iter().all(u8::is_ascii_digit)
        && v[7] == b'-'
        && v[8..10].iter().all(u8::is_ascii_digit)
        && v[10] == b'-'
}

/// The script's date-slug check: a date, a dash, then two or more letters, digits, underscore,
/// and dash, ending in an alphanumeric.
fn date_slug_ok(v: &[u8]) -> bool {
    if v.len() < 13 || !date_slug_head(v) {
        return false;
    }
    let tail = &v[11..];
    tail.iter()
        .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        && tail.last().is_some_and(|c| c.is_ascii_alphanumeric())
}

/// The closer form: one or more date-slug targets, then (<verdict>: <reason>).
fn parse_closer(kind: &[u8], value: &[u8], sink: &mut Output) -> Result<Closer, i32> {
    let fail = |sink: &mut Output, why: &[u8]| -> i32 {
        let lower: &[u8] = if kind == b"CLOSES" {
            b"closes"
        } else {
            b"supersedes"
        };
        line(&cat(&[
            b"record: error: --",
            lower,
            b" takes <slug> (<verdict>: <reason>) with a verdict of done, superseded, dropped, folded, harvested, or discarded and a non-empty reason; ",
            why,
            b": '",
            value,
            b"' (ERR_INVALID_ARGUMENT)",
        ]), sink);
        1
    };
    let Some(open) = value.iter().position(|&c| c == b'(') else {
        return Err(fail(sink, b"no (<verdict>: <reason>) given"));
    };
    let ts = &value[..open];
    let inner = &value[open + 1..];
    let Some(close) = inner.iter().position(|&c| c == b')') else {
        return Err(fail(sink, b"an unclosed reason"));
    };
    let after = &inner[close + 1..];
    if after.iter().any(|&c| matches!(c, b'(' | b')')) || inner[..close].contains(&b'(') {
        return Err(fail(sink, b"a closer reason holds no parenthesis"));
    }
    if after.iter().any(|&c| !matches!(c, b' ' | b'\t')) {
        return Err(fail(sink, b"text after the reason"));
    }
    let body = &inner[..close];
    let Some(colon) = body.iter().position(|&c| c == b':') else {
        return Err(fail(sink, b"no verdict before the reason"));
    };
    let verdict = trim(&body[..colon]);
    let reason = trim(&body[colon + 1..]);
    if !VERDICTS.contains(&verdict) {
        return Err(fail(sink, &cat(&[b"unknown verdict '", verdict, b"'"])));
    }
    if reason.is_empty() {
        return Err(fail(sink, b"an empty reason"));
    }
    if legacy_delimiter(ts) {
        return Err(fail(sink, b"the legacy spaced-hyphen delimiter"));
    }
    let targets: Vec<Vec<u8>> = ts
        .split(|&c| matches!(c, b' ' | b'\t' | b'\n'))
        .filter(|t| !t.is_empty())
        .map(|t| t.to_vec())
        .collect();
    if targets.is_empty() {
        return Err(fail(sink, b"no target slug"));
    }
    for t in &targets {
        if !date_slug_ok(t) {
            return Err(fail(
                sink,
                &cat(&[
                    b"the target '",
                    t,
                    b"' is not a date-slug like 2026-09-17-example",
                ]),
            ));
        }
    }
    Ok(Closer {
        kind: kind.to_vec(),
        targets,
        verdict: Some(verdict.to_vec()),
        reason: Some(reason.to_vec()),
        ..Default::default()
    })
}

/// The legacy closer delimiter: a hyphen alone between blanks.
fn legacy_delimiter(ts: &[u8]) -> bool {
    ts.windows(3).any(|w| w == b" - " || w == b"\t-\t")
        || ts.windows(4).any(|w| w == b" -\t" || w == b"\t- ")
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
                    b"record: error: ",
                    key,
                    b" is not valid UTF-8 (ERR_INVALID_ARGUMENT)",
                ]),
                sink,
            );
            return Some(1);
        }
        None
    }

    fn list(&mut self, key: &[u8], values: &[&[u8]], sink: &mut Output) -> Option<i32> {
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

/// The gate line a stamped entry prints: today's bytes from the answer's data.
fn gate_line(g: &ctx_core::contract::RhythmGate) -> Vec<u8> {
    let mut line = cat(&[b"rhythm: ", &g.name, b" at ", &g.step, b" ", &g.gate]);
    match &g.next {
        None => line.extend_from_slice(b", its last gate\n"),
        Some(n) => {
            line.extend_from_slice(&cat(&[
                b"; next gate: ",
                n.step.to_string().as_bytes(),
                b" ",
                &n.gate,
            ]));
            if !n.outcome.is_empty() {
                line.extend_from_slice(&cat(&[b": ", &n.outcome]));
            }
            line.push(b'\n');
        }
    }
    line
}

/// The storage's deprecated root warning after the recorded line and the gate line.
fn warning(n: Option<ctx_core::contract::Notice>) -> &'static [u8] {
    match n {
        Some(ctx_core::contract::Notice::DeprecatedRoot) => wire::DEPRECATED_WARNING,
        None => b"",
    }
}

/// A run that answers otherwise is a contract breach, not a user's refusal.
fn breach(sink: &mut Output) -> i32 {
    line(b"entry.record: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)", sink);
    2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gate_line_reads_todays_words() {
        let last = ctx_core::contract::RhythmGate {
            name: b"probe".to_vec(),
            step: b"2".to_vec(),
            gate: b"CLOSE".to_vec(),
            next: None,
        };
        assert_eq!(
            gate_line(&last),
            b"rhythm: probe at 2 CLOSE, its last gate\n".to_vec()
        );
        let next = ctx_core::contract::RhythmGate {
            next: Some(ctx_core::contract::RhythmNext {
                step: 3,
                gate: b"LAND".to_vec(),
                outcome: b"the land gate".to_vec(),
            }),
            ..last
        };
        assert_eq!(
            gate_line(&next),
            b"rhythm: probe at 2 CLOSE; next gate: 3 LAND: the land gate\n".to_vec()
        );
    }
}
