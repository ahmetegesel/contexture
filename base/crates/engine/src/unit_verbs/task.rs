//! ctx unit task: the backlog's eight verbs, each with its argument wire, its refusals, the receipt
//! its write lands, and the task-landing point's hooks.

use std::collections::HashMap;
use std::io::Write;

use ctx_record::views::Inputs;

use super::refs_wire;
use super::wire::{self, cat, line, out, unknown};
use super::write_wire::{self, Payload};

pub fn run(root: &[u8], args: &[Vec<u8>]) -> i32 {
    let Some(sub) = args.first() else {
        return wire::usage(&[
            b"usage: ctx unit task <subcommand> <unit> [args...]",
            b"subcommands: add, update, start, complete, reopen, drop, list, show",
        ]);
    };
    let rest = &args[1..];
    match sub.as_slice() {
        b"add" | b"update" => field(root, sub, rest),
        b"start" | b"complete" | b"reopen" | b"drop" | b"show" => status(root, sub, rest),
        b"list" => list(root, rest),
        // dispatch refuses an unknown word first, so only a dash first argument reaches this
        // arm: it is no subcommand slot, and the shell answered it with this line
        other if other.first() == Some(&b'-') => {
            line(&cat(&[b"task: error: unknown subcommand '", other, b"' (add, update, start, complete, reopen, drop, list, show) (ERR_INVALID_ARGUMENT)"]));
            1
        }
        _ => 1,
    }
}

/// The next argument as a flag's value.
fn next_value(rest: &[Vec<u8>], i: &mut usize) -> Option<Vec<u8>> {
    *i += 1;
    rest.get(*i).cloned()
}

/// task add, task update: the declared fields, an update's no-field refusal, and the landing hooks.
fn field(root: &[u8], sub: &[u8], rest: &[Vec<u8>]) -> i32 {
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
    while i < rest.len() {
        let a = rest[i].as_slice();
        let inline = |lead: &str| a.strip_prefix(lead.as_bytes()).map(|v| v.to_vec());
        if let Some(v) = inline("--objective=") {
            objective = v;
            has_objective = true;
        } else if a == b"-o" {
            if let Some(v) = next_value(rest, &mut i) {
                objective = v;
                has_objective = true;
            }
        } else if let Some(v) = inline("--desc=").or_else(|| inline("--description=")) {
            desc = v;
        } else if a == b"-d" {
            if let Some(v) = next_value(rest, &mut i) {
                desc = v;
            }
        } else if let Some(v) = inline("--criteria=") {
            criteria = v;
        } else if a == b"-c" {
            if let Some(v) = next_value(rest, &mut i) {
                criteria = v;
            }
        } else if let Some(v) = inline("--details=") {
            details = v;
        } else if let Some(v) = inline("--refs=") {
            refs = v;
            has_refs = true;
        } else if a == b"-r" {
            if let Some(v) = next_value(rest, &mut i) {
                refs = v;
                has_refs = true;
            }
        } else if a == b"--json" {
            json = true;
        } else {
            return unknown(&label, a);
        }
        i += 1;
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
    let mut p = Payload::new(b"task");
    if sub == b"add" {
        let mut staged = p.kv(root, b"objective", &objective);
        for (k, v) in [
            (b"desc".as_slice(), &desc),
            (b"criteria", &criteria),
            (b"details", &details),
        ] {
            if !v.is_empty() && staged.is_ok() {
                staged = p.kv(root, k, v);
            }
        }
        if let Err(rc) = staged {
            return rc;
        }
        if let Some(rc) = refs_payload(root, &label, unit, &refs, &mut p) {
            return rc;
        }
        let a = wire::call(
            root,
            b"task.add",
            unit,
            std::slice::from_ref(&slug),
            p.into_map(),
        );
        if a.rc != 0 {
            return wire::through(&a);
        }
        if json {
            out(&a.out);
        } else {
            out(&cat(&[b"task added: ", &slug, b" (TODO)\n"]));
        }
        if !write_wire::point(
            root,
            b"task-landing",
            &[
                (b"CTX_UNIT", unit),
                (b"CTX_ACT", b"add"),
                (b"CTX_SLUGS", &slug),
            ],
        ) {
            line(b"ERROR: task-landing point failed (block hook)");
            return 1;
        }
        let _ = std::io::stderr().write_all(&a.err);
        return 0;
    }
    let mut nfield = 0;
    if has_objective && !objective.is_empty() {
        if let Err(rc) = p.kv(root, b"objective", &objective) {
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
            if let Err(rc) = p.kv(root, k, v) {
                return rc;
            }
            nfield = 1;
        }
    }
    if has_refs {
        if let Some(rc) = refs_payload(root, &label, unit, &refs, &mut p) {
            return rc;
        }
        nfield = 1;
    }
    if nfield == 0 {
        line(b"task update: error: no field to update (give --objective, --desc, --criteria, --details, or --refs) (ERR_INVALID_ARGUMENT)");
        return 1;
    }
    let a = wire::call(
        root,
        b"task.update",
        unit,
        std::slice::from_ref(&slug),
        p.into_map(),
    );
    if a.rc != 0 {
        return wire::through(&a);
    }
    if json {
        out(&a.out);
    } else {
        out(&cat(&[b"task updated: ", &slug, b"\n"]));
    }
    let _ = std::io::stderr().write_all(&a.err);
    0
}

/// task start, complete, reopen, drop, show: one status move per verb, its receipt, and its hook.
fn status(root: &[u8], sub: &[u8], rest: &[Vec<u8>]) -> i32 {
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
    let mut i = 2;
    while i < rest.len() {
        let a = rest[i].as_slice();
        match (sub, a) {
            (b"complete", _) if a.starts_with(b"--evidence=") => evidence = a[11..].to_vec(),
            (b"complete", b"-e") => {
                if let Some(v) = next_value(rest, &mut i) {
                    evidence = v;
                }
            }
            (b"drop", _) if a.starts_with(b"--reason=") => reason = a[9..].to_vec(),
            (b"drop", b"-r") => {
                if let Some(v) = next_value(rest, &mut i) {
                    reason = v;
                }
            }
            (_, b"--json") => json = true,
            (_, _) if a.first() == Some(&b'-') => return unknown(&label, a),
            (b"complete", _) | (b"drop", _) => {
                npos += 1;
                if npos != 1 {
                    return unknown(&label, a);
                }
                if sub == b"complete" {
                    if evidence.is_empty() {
                        evidence = a.to_vec();
                    }
                } else if !a.is_empty() {
                    reason = a.to_vec();
                }
            }
            _ => return unknown(&label, a),
        }
        i += 1;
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
            let func: &[u8] = if sub == b"start" {
                b"task.start"
            } else {
                b"task.reopen"
            };
            let a = wire::call(root, func, unit, std::slice::from_ref(slug), HashMap::new());
            if a.rc != 0 {
                return wire::through(&a);
            }
            if json {
                out(&a.out);
            } else if sub == b"start" {
                out(&cat(&[b"task started: ", slug, b" (IN_PROGRESS)\n"]));
            } else {
                out(&cat(&[b"task reopened: ", slug, b" (TODO)\n"]));
            }
            if !write_wire::point(
                root,
                b"task-landing",
                &[(b"CTX_UNIT", unit), (b"CTX_ACT", sub), (b"CTX_SLUGS", slug)],
            ) {
                line(b"ERROR: task-landing point failed (block hook)");
                return 1;
            }
            let _ = std::io::stderr().write_all(&a.err);
            0
        }
        b"show" => {
            if let Some(rc) = write_wire::scratch(root) {
                return rc;
            }
            let a = wire::call(
                root,
                b"task.get",
                unit,
                std::slice::from_ref(slug),
                HashMap::new(),
            );
            if a.rc != 0 {
                return wire::through(&a);
            }
            if json {
                return wire::ok(&a, &a.out);
            }
            match wire::view(
                &a.out,
                &Inputs {
                    view: b"task_show".to_vec(),
                    ..Inputs::default()
                },
            ) {
                Ok(r) => wire::ok(&a, &r.out),
                Err(rc) => rc,
            }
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
            let mut p = Payload::new(b"task");
            if let Err(rc) = p
                .kv(root, b"evidence", &evidence)
                .and_then(|_| p.kv(root, b"date", &write_wire::today()))
            {
                return rc;
            }
            let a = wire::call(
                root,
                b"task.complete",
                unit,
                std::slice::from_ref(slug),
                p.into_map(),
            );
            if a.rc != 0 {
                return wire::through(&a);
            }
            if json {
                out(&a.out);
            } else {
                out(&cat(&[b"task completed: ", slug, b" (DONE)\n"]));
            }
            if !write_wire::point(
                root,
                b"task-landing",
                &[
                    (b"CTX_UNIT", unit),
                    (b"CTX_ACT", b"complete"),
                    (b"CTX_SLUGS", slug),
                ],
            ) {
                line(b"ERROR: task-landing point failed (block hook)");
                return 1;
            }
            let _ = std::io::stderr().write_all(&a.err);
            0
        }
        _ => {
            if reason.contains(&b'\r') {
                line(b"ERROR: embedded carriage return in a field value (the dialect is LF)");
                return 1;
            }
            if let Some(rc) = write_wire::no_nl(b"--reason", &reason) {
                return rc;
            }
            let mut p = Payload::new(b"task");
            if let Err(rc) = p
                .kv(root, b"reason", &reason)
                .and_then(|_| p.kv(root, b"date", &write_wire::today()))
            {
                return rc;
            }
            let a = wire::call(
                root,
                b"task.drop",
                unit,
                std::slice::from_ref(slug),
                p.into_map(),
            );
            if a.rc != 0 {
                return wire::through(&a);
            }
            if json {
                out(&a.out);
            } else {
                out(&cat(&[b"task dropped: ", slug, b"\n"]));
            }
            if !write_wire::point(
                root,
                b"task-landing",
                &[
                    (b"CTX_UNIT", unit),
                    (b"CTX_ACT", b"drop"),
                    (b"CTX_SLUGS", slug),
                ],
            ) {
                line(b"ERROR: task-landing point failed (block hook)");
                return 1;
            }
            let _ = std::io::stderr().write_all(&a.err);
            0
        }
    }
}

/// task list: the status filter's vocabulary and the backlog view.
fn list(root: &[u8], rest: &[Vec<u8>]) -> i32 {
    let Some(unit) = rest.first() else {
        line(b"task list: error: missing unit argument");
        return 1;
    };
    if wire::unit_ok(b"task list", unit) != 0 {
        return 1;
    }
    let mut filter: Vec<u8> = Vec::new();
    let mut json = false;
    let mut i = 1;
    while i < rest.len() {
        let a = rest[i].as_slice();
        if let Some(v) = a.strip_prefix(b"--status=") {
            filter = v.to_vec();
        } else if a == b"-s" {
            if let Some(v) = next_value(rest, &mut i) {
                filter = v;
            }
        } else if a == b"--json" {
            json = true;
        } else {
            return unknown(b"task list", a);
        }
        i += 1;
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
    let a = wire::call(root, b"task.list", unit, &[canon.to_vec()], HashMap::new());
    if a.rc != 0 {
        return wire::through(&a);
    }
    if json {
        return wire::ok(&a, &a.out);
    }
    match wire::view(
        &a.out,
        &Inputs {
            view: b"task_list".to_vec(),
            ..Inputs::default()
        },
    ) {
        Ok(r) => wire::ok(&a, &r.out),
        Err(rc) => rc,
    }
}

/// refs_payload: the REFS list split on blanks and commas, each a full address whose target
/// exists, one per payload line.
fn refs_payload(
    root: &[u8],
    label: &[u8],
    unit: &[u8],
    value: &[u8],
    p: &mut Payload,
) -> Option<i32> {
    let split = refs_split(value);
    for r in &split {
        if let Some(rc) = refs_wire::ok(root, label, r, unit) {
            return Some(rc);
        }
    }
    if let Some(rc) = refs_wire::exist(root, label, &split) {
        return Some(rc);
    }
    let listed: Vec<&[u8]> = split.iter().map(|r| r.as_slice()).collect();
    p.list(root, b"refs", &listed).err()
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
