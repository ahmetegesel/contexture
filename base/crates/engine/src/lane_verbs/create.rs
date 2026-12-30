//! ctx lane create: the recipe composed from the brief's flags, stored with an empty lane
//! journal, and the dispatch prompt it prints; a --report value that is a name alone, or whose
//! name its address could not carry, refuses rc 1 naming the fix, by the core's one section
//! shape, which the report check holds the written report to.

use ctx_storage::{flags, records};

use ctx_core::job::{Caller, Job, LaneBrief, LaneCreate, LaneSource};

use crate::stream::Output;
use crate::unit_verbs::refs_wire;
use crate::unit_verbs::wire::{self, cat, line};

struct Brief {
    goal: Vec<u8>,
    branch: Vec<u8>,
    writes: Vec<u8>,
    rhythm: Vec<u8>,
    substrate: Vec<u8>,
    scope: Vec<Vec<u8>>,
    report: Vec<Vec<u8>>,
    refs: Vec<Vec<u8>>,
    tasks: Vec<Vec<u8>>,
    decisions: Vec<Vec<u8>>,
    facts: Vec<Vec<u8>>,
    replace: bool,
    order: Vec<(Vec<u8>, Vec<u8>)>,
}

impl Brief {
    fn new() -> Brief {
        Brief {
            goal: Vec::new(),
            branch: Vec::new(),
            writes: Vec::new(),
            rhythm: Vec::new(),
            substrate: Vec::new(),
            scope: Vec::new(),
            report: Vec::new(),
            refs: Vec::new(),
            tasks: Vec::new(),
            decisions: Vec::new(),
            facts: Vec::new(),
            replace: false,
            order: Vec::new(),
        }
    }
}

fn fail(lbl: &[u8], m: &[u8], sink: &mut Output) -> i32 {
    line(
        &crate::refuse::body(lbl, Some(b"ERR_INVALID_ARGUMENT"), m),
        sink,
    );
    1
}

fn usage(sink: &mut Output) -> i32 {
    line(b"usage: ctx lane create <unit> <lane-slug> --goal=... --branch=... --writes=... --scope=... --report=... [optional flags] (ctx lane help create)", sink);
    1
}

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let lbl = b"lane create".to_vec();
    if args.len() < 2 {
        return usage(sink);
    }
    let unit = args[0].clone();
    let lane = args[1].clone();
    if unit.first() == Some(&b'-') {
        return wire::unknown(&lbl, &crate::unit_verbs::alias::flag_name(&unit), sink);
    }
    if lane.first() == Some(&b'-') {
        return wire::unknown(&lbl, &crate::unit_verbs::alias::flag_name(&lane), sink);
    }
    if !wire::slug_ok(&unit) {
        return fail(&lbl, &cat(&[b"malformed unit '", &unit, b"'"]), sink);
    }
    if !wire::slug_ok(&lane) {
        return fail(&lbl, &cat(&[b"malformed lane '", &lane, b"'"]), sink);
    }
    if crate::unit_verbs::records_wire::unit_takes_records(inputs, &unit) {
        const FLAGS: &[flags::Flag] = &[
            flags::value(b"goal"),
            flags::value(b"branch"),
            flags::value(b"writes"),
            flags::value(b"scope"),
            flags::value(b"report"),
            flags::value(b"part-of"),
            flags::value(b"ref"),
            flags::value(b"task"),
            flags::value(b"decision"),
            flags::value(b"rhythm"),
            flags::value(b"fact"),
            flags::value(b"substrate"),
            flags::word(b"replace"),
        ];
        let parsed = match crate::unit_verbs::records_wire::parse(
            &args[2..],
            FLAGS,
            b"lane delegate",
            b"lane",
            sink,
        ) {
            Ok(p) => p,
            Err(rc) => return rc,
        };
        let mut operands = vec![unit, lane];
        operands.extend(parsed.operands);
        let mut flags = parsed.flags;
        if !flags.iter().any(|f| f.name == b"part-of") {
            flags.push(crate::unit_verbs::alias::word_flag(
                ctx_core::unit_records::ALIAS_FILL_UNIT_FLAG,
            ));
        }
        let job = Job::RecordLaneDelegate(crate::unit_verbs::alias::job(
            inputs, operands, flags, false,
        ));
        return crate::unit_verbs::alias::run(inputs, &job, sink);
    }
    let mut b = Brief::new();
    let mut i = 2;
    while i < args.len() {
        let a = args[i].as_slice();
        let mut take_value = |name: &[u8], sink: &mut Output| -> Result<Vec<u8>, i32> {
            i += 1;
            let Some(v) = args.get(i) else {
                return Err(fail(&lbl, &cat(&[b"--", name, b" needs a value"]), sink));
            };
            Ok(v.clone())
        };
        match a {
            b"--goal" | b"--branch" | b"--writes" | b"--rhythm" | b"--substrate" => {
                let name = &a[2..];
                let v = match take_value(name, sink) {
                    Ok(v) => v,
                    Err(rc) => return rc,
                };
                if let Err(rc) = once(&lbl, &mut b, name, v, sink) {
                    return rc;
                }
            }
            b"--scope" | b"--report" | b"--ref" | b"--task" | b"--decision" | b"--fact" => {
                let name = &a[2..];
                let v = match take_value(name, sink) {
                    Ok(v) => v,
                    Err(rc) => return rc,
                };
                many(&mut b, name, v);
            }
            b"--replace" => {
                if b.replace {
                    return fail(&lbl, b"--replace given twice", sink);
                }
                b.replace = true;
            }
            _ => {
                if let Some((name, v)) = eq_flag(a) {
                    if matches!(
                        name,
                        b"goal" | b"branch" | b"writes" | b"rhythm" | b"substrate"
                    ) {
                        if let Err(rc) = once(&lbl, &mut b, name, v, sink) {
                            return rc;
                        }
                    } else if matches!(
                        name,
                        b"scope" | b"report" | b"ref" | b"task" | b"decision" | b"fact"
                    ) {
                        many(&mut b, name, v);
                    } else {
                        return wire::unknown(&lbl, a, sink);
                    }
                } else {
                    return wire::unknown(&lbl, a, sink);
                }
            }
        }
        i += 1;
    }

    let mut missing: Vec<u8> = Vec::new();
    for (name, purpose) in [
        (
            b"goal".as_slice(),
            b"the deliverable or decision the lane feeds, and where it stops".as_slice(),
        ),
        (
            b"branch",
            b"the checkout or worktree and its branch, at a commit",
        ),
        (
            b"writes",
            b"read only, or the roots it edits and how it commits",
        ),
        (b"scope", b"a step or question with its exit condition"),
        (
            b"report",
            b"a section the report owes: its name and what it carries",
        ),
    ] {
        let n = match name {
            b"goal" => !b.goal.is_empty(),
            b"branch" => !b.branch.is_empty(),
            b"writes" => !b.writes.is_empty(),
            b"scope" => !b.scope.is_empty(),
            _ => !b.report.is_empty(),
        };
        if n {
            continue;
        }
        if !missing.is_empty() {
            missing.extend_from_slice(b", ");
        }
        missing.extend_from_slice(&cat(&[b"--", name, b" (", purpose, b")"]));
    }
    if !missing.is_empty() {
        return fail(
            &lbl,
            &cat(&[
                b"missing ",
                &missing,
                b"; the brief comes only as flags, stdin is never read: ctx lane help create",
            ]),
            sink,
        );
    }

    for (f, v) in &b.order {
        if v.contains(&b'\r') {
            return fail(
                &lbl,
                &cat(&[b"--", f, b" holds a carriage return; the dialect is LF"]),
                sink,
            );
        }
        if v.contains(&b'\n') {
            return fail(
                &lbl,
                &cat(&[b"--", f, b" holds a newline; each value is one line"]),
                sink,
            );
        }
        if !records::utf8_ok(v) {
            return fail(&lbl, &cat(&[f, b" is not valid UTF-8"]), sink);
        }
    }

    for r in &b.report {
        let named = ctx_core::lanes::report_value_section(r);
        let name = named.unwrap_or(r);
        if !ctx_core::lanes::section_name_ok(name) {
            let fix = section_fix(name);
            return fail(
                &lbl,
                &cat(&[
                    b"report section '",
                    &records::esc(name),
                    b"' is not an addressable name: a letter or digit, then letters, digits, underscore, dash; write '",
                    &fix,
                    b" :: <what it carries>'",
                ]), sink);
        }
        if named.is_none() {
            return fail(
                &lbl,
                &cat(&[
                    b"report section '",
                    &records::esc(name),
                    b"' is a name alone: a --report value is the section's name, ' :: ', and what it carries; write '",
                    name,
                    b" :: <what it carries>'",
                ]), sink);
        }
    }

    for r in &b.refs {
        if let Some(rc) = refs_wire::ok(inputs, &lbl, r, &unit, sink) {
            return rc;
        }
    }
    for t in &b.tasks {
        let ok = t.strip_prefix(b"unit#").is_some_and(|r| {
            r.iter().position(|&c| c == b'/').is_some_and(|p| {
                let (u, tail) = (&r[..p], &r[p + 1..]);
                wire::slug_ok(u) && tail.strip_prefix(b"task/").is_some_and(wire::slug_ok)
            })
        });
        if ok {
            continue;
        }
        if let Some(slug) = t.strip_prefix(b"backlog#") {
            if wire::slug_ok(slug) {
                return fail(
                    &lbl,
                    &cat(&[
                        b"malformed task '",
                        t,
                        b"': a task is unit#<unit>/task/<slug>; write unit#",
                        &unit,
                        b"/task/",
                        slug,
                    ]),
                    sink,
                );
            }
        }
        return fail(
            &lbl,
            &cat(&[
                b"malformed task '",
                t,
                b"': a task is unit#<unit>/task/<slug>",
            ]),
            sink,
        );
    }
    for d in &b.decisions {
        let ok = d.strip_prefix(b"unit#").is_some_and(|r| {
            r.iter().position(|&c| c == b'/').is_some_and(|p| {
                let (u, tail) = (&r[..p], &r[p + 1..]);
                wire::slug_ok(u) && tail.strip_prefix(b"entry/").is_some_and(wire::slug_ok)
            })
        });
        if ok {
            continue;
        }
        if let Some(slug) = d.strip_prefix(b"journal#") {
            if wire::slug_ok(slug) {
                return fail(
                    &lbl,
                    &cat(&[
                        b"malformed decision '",
                        d,
                        b"': a decision is unit#<unit>/entry/<slug>; write unit#",
                        &unit,
                        b"/entry/",
                        slug,
                    ]),
                    sink,
                );
            }
        }
        return fail(
            &lbl,
            &cat(&[
                b"malformed decision '",
                d,
                b"': a decision is unit#<unit>/entry/<slug>",
            ]),
            sink,
        );
    }
    let brief = LaneBrief {
        goal: b.goal.clone(),
        branch: b.branch.clone(),
        writes: b.writes.clone(),
        rhythm: b.rhythm.clone(),
        substrate: b.substrate.clone(),
        scope: b.scope.clone(),
        report: b.report.clone(),
        refs: b.refs.clone(),
        tasks: b.tasks.clone(),
        decisions: b.decisions.clone(),
        facts: b.facts.clone(),
    };
    let job = Job::LaneCreate(LaneCreate {
        caller: Caller::default(),
        unit: unit.clone(),
        lane: lane.clone(),
        source: LaneSource::Brief(Box::new(brief)),
        replace: b.replace,
    });
    match wire::job(inputs, &job) {
        wire::Ran::Answered { notice, .. } => {
            let act: &[u8] = if b.replace { b"replaced" } else { b"created" };
            wire::out(
                &cat(&[b"lane ", act, b": ", &lane, b" in ", &unit, b"\n\n"]),
                sink,
            );
            wire::out(
                b"dispatch prompt (the subagent's launch message; never stored):\n",
                sink,
            );
            let mut prompt = cat(&[
                b"You are a dispatched subagent working lane ",
                &lane,
                b" of unit ",
                &unit,
                b". Your full brief is the lane recipe: read it first and follow it exactly: ctx lane show ",
                &unit,
                b" ",
                &lane,
                b" recipe\nHard rules: never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/",
                &unit,
                b"/",
                &lane,
                b"/; a harness permission prompt for a path outside the workspace is the signal to stop and report, never an ask to reach. Every raw shell command runs through ctx run <cmd>, or piped through it, and ctx verbs run directly; never leave a background process running when you finish; a command that hangs is stopped, never abandoned. The record only through ctx: your record writes are your lane journal and your report, plus only what the recipe's write scope adds.\nReturn a short summary only; the report carries the substance.\n",
            ]);
            if prompt.last() != Some(&b'\n') {
                prompt.push(b'\n');
            }
            wire::out(&prompt, sink);
            sink.err(&wire::warning(notice));
            0
        }
        wire::Ran::Refused(r) => wire::refused(&r, sink),
        wire::Ran::Failed { rc, err } => {
            sink.err(&err);
            rc
        }
    }
}

fn once(lbl: &[u8], b: &mut Brief, name: &[u8], v: Vec<u8>, sink: &mut Output) -> Result<(), i32> {
    if v.is_empty() {
        return Ok(());
    }
    let set = match name {
        b"goal" => &mut b.goal,
        b"branch" => &mut b.branch,
        b"writes" => &mut b.writes,
        b"rhythm" => &mut b.rhythm,
        _ => &mut b.substrate,
    };
    if !set.is_empty() {
        line(
            &cat(&[
                lbl,
                b": error: --",
                name,
                b" given twice; it takes one value (ERR_INVALID_ARGUMENT)",
            ]),
            sink,
        );
        return Err(1);
    }
    *set = v.clone();
    b.order.push((name.to_vec(), v));
    Ok(())
}

fn many(b: &mut Brief, name: &[u8], v: Vec<u8>) {
    if v.is_empty() && !matches!(name, b"ref" | b"task" | b"decision") {
        return;
    }
    match name {
        b"scope" => b.scope.push(v.clone()),
        b"report" => b.report.push(v.clone()),
        b"ref" => b.refs.push(v.clone()),
        b"task" => b.tasks.push(v.clone()),
        b"decision" => b.decisions.push(v.clone()),
        _ => b.facts.push(v.clone()),
    }
    b.order.push((name.to_vec(), v));
}

fn eq_flag(a: &[u8]) -> Option<(&[u8], Vec<u8>)> {
    match flags::classify(a) {
        flags::Kind::Flag {
            name,
            value: Some(v),
        } => Some((name, v.to_vec())),
        _ => None,
    }
}

/// The address the refusal names as the fix: the same name with every byte the address rule
/// refuses read as a dash, and a head when it would start outside the rule.
fn section_fix(name: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = name
        .iter()
        .map(|&c| {
            if c.is_ascii_alphanumeric() || c == b'_' || c == b'-' {
                c
            } else {
                b'-'
            }
        })
        .collect();
    if out.first().is_none_or(|c| !c.is_ascii_alphanumeric()) {
        out = cat(&[b"SECTION-", &out]);
    }
    out
}
