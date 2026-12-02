//! ctx unit record: an append-only journal event with its date and active anchor, its refs, its
//! closers, and a stamped write's next gate line.

use std::io::Write;

use super::refs_wire;
use super::wire::{self, cat, line, out, unknown};
use super::write_wire::{self, Payload};

const VERDICTS: &[&[u8]] = &[
    b"done",
    b"superseded",
    b"dropped",
    b"folded",
    b"harvested",
    b"discarded",
];

struct Closer {
    kind: Vec<u8>,
    targets: Vec<Vec<u8>>,
    verdict: Vec<u8>,
    reason: Vec<u8>,
}

pub fn run(root: &[u8], args: &[Vec<u8>]) -> i32 {
    let Some(unit) = args.first() else {
        return usage();
    };
    if !wire::slug_ok(unit) {
        return usage();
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
                    None => return need(a),
                };
                has_what = true;
                kept = Some(what.clone());
            }
            b"--group" | b"-g" => {
                group = match next_value(rest, &mut i) {
                    Some(v) => v,
                    None => return need(a),
                };
                kept = Some(group.clone());
            }
            b"--thread" | b"-t" => {
                thread = match next_value(rest, &mut i) {
                    Some(v) => v,
                    None => return need(a),
                };
                kept = Some(thread.clone());
            }
            b"--rhythm" => {
                rhythm = match next_value(rest, &mut i) {
                    Some(v) => v,
                    None => return need(a),
                };
                kept = Some(rhythm.clone());
            }
            b"--ref" | b"-r" => {
                let v = match next_value(rest, &mut i) {
                    Some(v) => v,
                    None => return need(a),
                };
                refs.push(v.clone());
                kept = Some(v);
            }
            b"--closes" => {
                let v = match next_value(rest, &mut i) {
                    Some(v) => v,
                    None => return need(a),
                };
                closers.push((b"CLOSES".to_vec(), v.clone()));
                kept = Some(v);
            }
            b"--supersedes" => {
                let v = match next_value(rest, &mut i) {
                    Some(v) => v,
                    None => return need(a),
                };
                closers.push((b"SUPERSEDES".to_vec(), v.clone()));
                kept = Some(v);
            }
            b"--knowledge" | b"-k" => knowledge = true,
            b"--slug" => {
                slug = match next_value(rest, &mut i) {
                    Some(v) => v,
                    None => return need(a),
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
                _ => return unknown(b"record", a),
            },
        }
        if let Some(v) = kept {
            vals.push(v);
        }
        i += 1;
    }

    for v in &vals {
        if v.contains(&b'\r') {
            line(b"ERROR: embedded carriage return in a record flag value (the dialect is LF)");
            return 1;
        }
    }
    for v in &vals {
        if v.contains(&b'\n') {
            line(b"ERROR: embedded newline in a record flag value (one line)");
            return 1;
        }
    }
    if !has_what || what.is_empty() {
        line(b"record: error: missing required --what parameter (ERR_INVALID_ARGUMENT)");
        return 1;
    }
    if !group.is_empty() && !wire::slug_ok(&group) {
        line(&cat(&[
            b"ERROR: GROUP malformed: ",
            &group,
            b" (letters, digits, underscore, dash; starts alphanumeric)",
        ]));
        return 1;
    }
    if thread.is_empty() || thread == b"true" || thread == b"false" {
        line(&cat(&[
            b"ERROR: THREAD malformed: [",
            &thread,
            b"] (what the unit awaits, or none)",
        ]));
        return 1;
    }
    let mut gate_line: Vec<u8> = Vec::new();
    if !rhythm.is_empty() {
        match crate::rhythm::stamp_check(root, &rhythm) {
            Ok(l) => gate_line = l,
            Err(rc) => return rc,
        }
    }
    for r in &refs {
        if let Some(rc) = refs_wire::ok(root, b"record", r, unit) {
            return rc;
        }
    }
    let today = write_wire::today();
    if !slug.is_empty() {
        if !date_slug_head(&slug) {
            slug = cat(&[&today, b"-", &slug]);
        }
        if !date_slug_ok(&slug) {
            line(&cat(&[
                b"ERROR: malformed entry slug: ",
                &slug,
                b" (a date-slug like 2026-09-17-example)",
            ]));
            return 1;
        }
    }
    let mut parsed: Vec<Closer> = Vec::new();
    for (kind, value) in &closers {
        match parse_closer(kind, value) {
            Ok(c) => parsed.push(c),
            Err(rc) => return rc,
        }
    }

    let mut p = Payload::new(b"record");
    let mut staged = p.kv(root, b"what", &what);
    if !group.is_empty() && staged.is_ok() {
        staged = p.kv(root, b"group", &group);
    }
    if staged.is_ok() {
        staged = p.kv(root, b"thread", &thread);
    }
    if !rhythm.is_empty() && staged.is_ok() {
        staged = p.kv(root, b"rhythm", &rhythm);
    }
    if staged.is_ok() {
        staged = p.kv(
            root,
            b"knowledge",
            if knowledge { b"true" } else { b"false" },
        );
    }
    if let Err(rc) = staged {
        return rc;
    }
    if let Some(rc) = refs_wire::exist(root, b"record", &refs) {
        return rc;
    }
    let listed: Vec<&[u8]> = refs.iter().map(|r| r.as_slice()).collect();
    if let Err(rc) = p.list(root, b"refs", &listed) {
        return rc;
    }
    let mut staged = p.kv(root, b"closers.count", parsed.len().to_string().as_bytes());
    for (i, c) in parsed.iter().enumerate() {
        let n = (i + 1).to_string();
        let base = |k: &[u8]| cat(&[b"closers.", n.as_bytes(), b".", k]);
        if staged.is_ok() {
            staged = p.kv(root, &base(b"kind"), &c.kind);
        }
        if staged.is_ok() {
            staged = p.kv(
                root,
                &base(b"targets.count"),
                c.targets.len().to_string().as_bytes(),
            );
        }
        for (j, t) in c.targets.iter().enumerate() {
            if staged.is_ok() {
                let key = base(&cat(&[b"targets.", (j + 1).to_string().as_bytes()]));
                staged = p.kv(root, &key, t);
            }
        }
        if staged.is_ok() {
            staged = p.kv(root, &base(b"verdict"), &c.verdict);
        }
        if staged.is_ok() {
            staged = p.kv(root, &base(b"reason"), &c.reason);
        }
    }
    if let Err(rc) = staged {
        return rc;
    }
    if !slug.is_empty() {
        if let Err(rc) = p.kv(root, b"slug", &slug) {
            return rc;
        }
    }
    let staged = p
        .kv(root, b"date", &today)
        .and_then(|_| p.kv(root, b"epoch", &write_wire::epoch()));
    if let Err(rc) = staged {
        return rc;
    }
    let a = wire::call(root, b"entry.record", unit, &[], p.into_map());
    if a.rc != 0 {
        return wire::through(&a);
    }
    let recorded = write_wire::field(&a.out, b"entry.slug");
    out(&cat(&[b"recorded entry: ", &recorded, b"\n"]));
    if !gate_line.is_empty() {
        let _ = std::io::stdout().write_all(&cat(&[&gate_line, b"\n"]));
    }
    let _ = std::io::stderr().write_all(&a.err);
    0
}

fn usage() -> i32 {
    wire::usage(&[b"usage: ctx unit record <unit> --what=\"...\" [flags...]"])
}

/// The next argument as a flag's value.
fn next_value(rest: &[Vec<u8>], i: &mut usize) -> Option<Vec<u8>> {
    *i += 1;
    rest.get(*i).cloned()
}

fn need(flag: &[u8]) -> i32 {
    line(&cat(&[
        b"record: error: ",
        flag,
        b" needs a value (ERR_INVALID_ARGUMENT)",
    ]));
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
fn parse_closer(kind: &[u8], value: &[u8]) -> Result<Closer, i32> {
    let fail = |why: &[u8]| -> i32 {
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
        ]));
        1
    };
    let Some(open) = value.iter().position(|&c| c == b'(') else {
        return Err(fail(b"no (<verdict>: <reason>) given"));
    };
    let ts = &value[..open];
    let inner = &value[open + 1..];
    let Some(close) = inner.iter().position(|&c| c == b')') else {
        return Err(fail(b"an unclosed reason"));
    };
    let after = &inner[close + 1..];
    if after.iter().any(|&c| matches!(c, b'(' | b')')) || inner[..close].contains(&b'(') {
        return Err(fail(b"a closer reason holds no parenthesis"));
    }
    if after.iter().any(|&c| !matches!(c, b' ' | b'\t')) {
        return Err(fail(b"text after the reason"));
    }
    let body = &inner[..close];
    let Some(colon) = body.iter().position(|&c| c == b':') else {
        return Err(fail(b"no verdict before the reason"));
    };
    let verdict = trim(&body[..colon]);
    let reason = trim(&body[colon + 1..]);
    if !VERDICTS.iter().any(|v| *v == verdict) {
        return Err(fail(&cat(&[b"unknown verdict '", verdict, b"'"])));
    }
    if reason.is_empty() {
        return Err(fail(b"an empty reason"));
    }
    if legacy_delimiter(ts) {
        return Err(fail(b"the legacy spaced-hyphen delimiter"));
    }
    let targets: Vec<Vec<u8>> = ts
        .split(|&c| matches!(c, b' ' | b'\t' | b'\n'))
        .filter(|t| !t.is_empty())
        .map(|t| t.to_vec())
        .collect();
    if targets.is_empty() {
        return Err(fail(b"no target slug"));
    }
    for t in &targets {
        if !date_slug_ok(t) {
            return Err(fail(&cat(&[
                b"the target '",
                t,
                b"' is not a date-slug like 2026-09-17-example",
            ])));
        }
    }
    Ok(Closer {
        kind: kind.to_vec(),
        targets,
        verdict: verdict.to_vec(),
        reason: reason.to_vec(),
    })
}

/// The legacy closer delimiter: a hyphen alone between blanks.
fn legacy_delimiter(ts: &[u8]) -> bool {
    ts.windows(3).any(|w| w == b" - " || w == b"\t-\t")
        || ts.windows(4).any(|w| w == b" -\t" || w == b"\t- ")
}

fn trim(v: &[u8]) -> &[u8] {
    let mut a = 0;
    let mut b = v.len();
    while a < b && matches!(v[a], b' ' | b'\t') {
        a += 1;
    }
    while b > a && matches!(v[b - 1], b' ' | b'\t') {
        b -= 1;
    }
    &v[a..b]
}
