//! ctx lane create: the recipe composed from the brief's flags, stored with an empty lane
//! journal, and the dispatch prompt it prints; a report section name its address could not
//! carry refuses rc 1 naming the fix.

use ctx_storage::{flags, records};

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

fn fail(lbl: &[u8], m: &[u8]) -> i32 {
    line(&crate::refuse::body(lbl, Some(b"ERR_INVALID_ARGUMENT"), m));
    1
}

fn usage() -> i32 {
    line(b"usage: ctx lane create <unit> <lane-slug> --goal=... --branch=... --writes=... --scope=... --report=... [optional flags] (ctx lane help create)");
    1
}

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let lbl = b"lane create".to_vec();
    if args.len() < 2 {
        return usage();
    }
    let unit = args[0].clone();
    let lane = args[1].clone();
    if !wire::slug_ok(&unit) {
        return fail(&lbl, &cat(&[b"malformed unit '", &unit, b"'"]));
    }
    if !wire::slug_ok(&lane) {
        return fail(&lbl, &cat(&[b"malformed lane '", &lane, b"'"]));
    }
    let mut b = Brief::new();
    let mut i = 2;
    while i < args.len() {
        let a = args[i].as_slice();
        let mut take_value = |name: &[u8]| -> Result<Vec<u8>, i32> {
            i += 1;
            let Some(v) = args.get(i) else {
                return Err(fail(&lbl, &cat(&[b"--", name, b" needs a value"])));
            };
            Ok(v.clone())
        };
        match a {
            b"--goal" | b"--branch" | b"--writes" | b"--rhythm" | b"--substrate" => {
                let name = &a[2..];
                let v = match take_value(name) {
                    Ok(v) => v,
                    Err(rc) => return rc,
                };
                if let Err(rc) = once(&lbl, &mut b, name, v) {
                    return rc;
                }
            }
            b"--scope" | b"--report" | b"--ref" | b"--task" | b"--decision" | b"--fact" => {
                let name = &a[2..];
                let v = match take_value(name) {
                    Ok(v) => v,
                    Err(rc) => return rc,
                };
                many(&mut b, name, v);
            }
            b"--replace" => {
                if b.replace {
                    return fail(&lbl, b"--replace given twice");
                }
                b.replace = true;
            }
            _ => {
                if let Some((name, v)) = eq_flag(a) {
                    if matches!(
                        name,
                        b"goal" | b"branch" | b"writes" | b"rhythm" | b"substrate"
                    ) {
                        if let Err(rc) = once(&lbl, &mut b, name, v) {
                            return rc;
                        }
                    } else if matches!(
                        name,
                        b"scope" | b"report" | b"ref" | b"task" | b"decision" | b"fact"
                    ) {
                        many(&mut b, name, v);
                    } else {
                        return wire::unknown(&lbl, a);
                    }
                } else {
                    return wire::unknown(&lbl, a);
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
        );
    }

    for (f, v) in &b.order {
        if v.contains(&b'\r') {
            return fail(
                &lbl,
                &cat(&[b"--", f, b" holds a carriage return; the dialect is LF"]),
            );
        }
        if v.contains(&b'\n') {
            return fail(
                &lbl,
                &cat(&[b"--", f, b" holds a newline; each value is one line"]),
            );
        }
        if !records::utf8_ok(v) {
            return fail(&lbl, &cat(&[f, b" is not valid UTF-8"]));
        }
    }

    for r in &b.report {
        let name = section_name(r);
        if !wire::slug_ok(&name) {
            let fix = section_fix(&name);
            return fail(
                &lbl,
                &cat(&[
                    b"report section '",
                    &records::esc(&name),
                    b"' is not an addressable name: a letter or digit, then letters, digits, underscore, dash; write '",
                    &fix,
                    b" :: <what it carries>'",
                ]),
            );
        }
    }

    let mut all_refs: Vec<Vec<u8>> = Vec::new();
    for r in &b.refs {
        if let Some(rc) = refs_wire::ok(root, &lbl, r, &unit) {
            return rc;
        }
        all_refs.push(r.clone());
    }
    for t in &b.tasks {
        let ok = t.strip_prefix(b"unit#").is_some_and(|r| {
            r.iter().position(|&c| c == b'/').is_some_and(|p| {
                let (u, tail) = (&r[..p], &r[p + 1..]);
                wire::slug_ok(u) && tail.strip_prefix(b"task/").is_some_and(wire::slug_ok)
            })
        });
        if ok {
            all_refs.push(t.clone());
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
            all_refs.push(d.clone());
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
        );
    }
    if !b.rhythm.is_empty() {
        if let Err(rc) = crate::rhythm::stamp_check(root, &b.rhythm) {
            return rc;
        }
    }
    if let Some(rc) = refs_wire::exist(root, &lbl, &all_refs) {
        return rc;
    }

    let doc = recipe(&b, &unit, &lane);
    let cargs: Vec<Vec<u8>> = if b.replace {
        vec![lane.clone(), b"replace".to_vec()]
    } else {
        vec![lane.clone()]
    };
    let a = wire::call_doc(root, b"lane.create", &unit, &cargs, doc);
    if a.rc != 0 {
        return wire::through(&a);
    }
    let act: &[u8] = if b.replace { b"replaced" } else { b"created" };
    wire::out(&cat(&[
        b"lane ", act, b": ", &lane, b" in ", &unit, b"\n\n",
    ]));
    wire::out(b"dispatch prompt (the subagent's launch message; never stored):\n");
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
        &lane,
        b"/; a harness permission prompt for a path outside the workspace is the signal to stop and report, never an ask to reach. Every shell command runs through ctx run; never leave a background process running when you finish; a command that hangs is stopped, never abandoned. The record only through ctx: your record writes are your lane journal and your report, plus only what the recipe's write scope adds.\nReturn a short summary only; the report carries the substance.\n",
    ]);
    if prompt.last() != Some(&b'\n') {
        prompt.push(b'\n');
    }
    wire::out(&prompt);
    let _ = std::io::Write::write_all(&mut std::io::stderr(), &a.err);
    0
}

fn once(lbl: &[u8], b: &mut Brief, name: &[u8], v: Vec<u8>) -> Result<(), i32> {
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
        line(&cat(&[
            lbl,
            b": error: --",
            name,
            b" given twice; it takes one value (ERR_INVALID_ARGUMENT)",
        ]));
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

/// The name before the first ` ::` a report section line carries, or the value whole when it
/// carries none.
fn section_name(v: &[u8]) -> Vec<u8> {
    let mut i = 0;
    while i + 3 <= v.len() {
        if &v[i..i + 3] == b" ::" && (i + 3 == v.len() || v[i + 3] == b' ') {
            return v[..i].to_vec();
        }
        i += 1;
    }
    v.to_vec()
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

fn recipe(b: &Brief, unit: &[u8], lane: &[u8]) -> Vec<u8> {
    let mut o = cat(&[
        b"@recipe ",
        lane,
        b"\n  UNIT: ",
        unit,
        b"\n  LANE: ",
        lane,
        b"\n  BRANCH: ",
        &b.branch,
        b"\n",
    ]);
    if !b.rhythm.is_empty() {
        o.extend_from_slice(&cat(&[b"  RHYTHM: ", &b.rhythm, b"\n"]));
    }
    if !b.tasks.is_empty() {
        o.extend_from_slice(&cat(&[b"  TASKS: ", &join(&b.tasks), b"\n"]));
    }
    if !b.decisions.is_empty() {
        o.extend_from_slice(&cat(&[b"  DECISIONS: ", &join(&b.decisions), b"\n"]));
    }
    o.extend_from_slice(&cat(&[b"\nGOAL ::\n  ", &b.goal, b"\n"]));
    if !b.refs.is_empty() {
        o.extend_from_slice(b"\nREFS ::\n");
        for r in &b.refs {
            o.extend_from_slice(&cat(&[b"  ", r, b"\n"]));
        }
    }
    o.extend_from_slice(b"\nSCOPE ::\n");
    for (i, s) in b.scope.iter().enumerate() {
        let n = (i + 1).to_string();
        o.extend_from_slice(&cat(&[b"  ", n.as_bytes(), b". ", s, b"\n"]));
    }
    if !b.facts.is_empty() {
        o.extend_from_slice(b"\nFACTS ::\n");
        for f in &b.facts {
            o.extend_from_slice(&cat(&[b"  ", f, b"\n"]));
        }
    }
    if !b.substrate.is_empty() {
        o.extend_from_slice(&cat(&[b"\nSUBSTRATE ::\n  ", &b.substrate, b"\n"]));
    }
    o.extend_from_slice(b"\nBOUNDARY (hard rules) ::\n");
    o.extend_from_slice(&cat(&[
        b"  1. never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/",
        lane,
        b"/; a harness permission prompt for a path outside the workspace is the signal to stop and report, never an ask to reach\n",
    ]));
    o.extend_from_slice(b"  2. every shell command runs through the runner: ctx run <cmd>, or piped through it; never leave a background process running when you finish; a command that hangs is stopped, never abandoned\n");
    o.extend_from_slice(&cat(&[
        b"  3. the record only through ctx: your record writes are your lane journal (ctx lane record ",
        unit,
        b" ",
        lane,
        b") and your report (ctx lane report ",
        unit,
        b" ",
        lane,
        b"), plus only what the write scope adds\n",
    ]));
    o.extend_from_slice(&cat(&[b"  4. write scope: ", &b.writes, b"\n"]));
    o.extend_from_slice(b"  5. a decision within this recipe is yours: decide it and journal it; a wall or a decision beyond it is drift: stop and report, never improvise past it\n");
    o.extend_from_slice(&cat(&[
        b"\nBOOT (read only, before any work) ::\n  the loader's law layer and both overlays (AGENTS.md, AGENTS.workspace.md, AGENTS.local.md); ctx unit load ",
        unit,
        b" until a page reads complete; this recipe (ctx lane show ",
        unit,
        b" ",
        lane,
        b" recipe); every REF it names, and each TASKS and DECISIONS item whole (ctx unit get <path>, the path everything after unit# in the address), since the load carries only the live journal and the open tasks whole. Your first lane journal entry is the load receipt: the refs loaded ride as --ref lines on that entry, never one per line inside the WHAT; an unresolved REF is a brief defect: stop and report it.\n",
    ]));
    o.extend_from_slice(&cat(&[
        b"\nJOURNAL ::\n  ctx lane record ",
        unit,
        b" ",
        lane,
        b" at action granularity as things happen: every command whose result is not obvious, every claim, decision point, and drift notice; each WHAT carries the action, its result, and why the next step follows; an entry awaiting an act outside the lane carries --thread.\n",
    ]));
    o.extend_from_slice(&cat(&[
        b"\nREPORT (ctx lane report ",
        unit,
        b" ",
        lane,
        b", the body on stdin; self-sufficient: the dispatcher reads only the report) ::\n  @report ",
        lane,
        b"\n  VERDICT :: done, partial, or drifted, with one line why\n  each section opens at column 0 as <NAME> ::, its text on that line or its body indented two spaces below, so unit#",
        unit,
        b"/lane/",
        lane,
        b"/report/<NAME> resolves it (ctx unit get ",
        unit,
        b"/lane/",
        lane,
        b"/report/<NAME>)\n",
    ]));
    for r in &b.report {
        o.extend_from_slice(&cat(&[b"  ", r, b"\n"]));
    }
    o.extend_from_slice(
        b"  The report and the journal land no matter the outcome; return a short summary only.\n",
    );
    o
}

fn join(v: &[Vec<u8>]) -> Vec<u8> {
    let mut o = Vec::new();
    for (i, x) in v.iter().enumerate() {
        if i > 0 {
            o.extend_from_slice(b", ");
        }
        o.extend_from_slice(x);
    }
    o
}
