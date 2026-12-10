//! ctx unit search: the record entities of the active units, one unit, or every unit, in the
//! shared search syntax, its rows merged in the board's unit order.

use std::collections::HashMap;
use std::io::Write;
use std::process::{Command, Stdio};

use ctx_record::views::Inputs;
use ctx_storage::flags;
use ctx_storage::sys::{path_of, placed};

use super::wire::{self, line};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let usage = |rc: i32| -> i32 {
        wire::usage(&[
            b"usage: ctx unit search \"<query>\" [--unit=<unit>] [--all] [--type=<type>] [--mode=<mode>] [--limit=N] [--json]",
            b"searches the record entities (tasks, entries, findings, lanes) of the active units, one unit, or every unit",
            b"options:",
            b"  --unit=<unit>       one unit, closed ones included",
            b"  --all               every unit, closed ones included",
            b"  --type=<type>       one entity type (task, entry, finding, lane, lane_entry, session, all)",
            b"  --mode=<mode>       exact, the one mode (the default)",
            b"  --limit=N           the rows shown, a positive whole number (default 20)",
            b"  --json              the answer {query, mode, total, rows}",
        ]) + rc
    };
    if args.is_empty() {
        return usage(0);
    }
    let refuse = |m: &[u8]| -> i32 {
        line(&wire::cat(&[
            b"search: error: ",
            m,
            b" (ERR_INVALID_ARGUMENT)",
        ]));
        1
    };
    let mut query: Option<Vec<u8>> = None;
    let mut only: Vec<u8> = Vec::new();
    let mut all = false;
    let mut etype: Vec<u8> = Vec::new();
    let mut mode = b"exact".to_vec();
    let mut limit = b"20".to_vec();
    let mut json = false;
    const FLAGS: &[flags::Flag] = &[
        flags::value(b"unit"),
        flags::word(b"all"),
        flags::value(b"type"),
        flags::value(b"mode"),
        flags::value(b"limit"),
        flags::word(b"json"),
        flags::value(b"entity"),
        flags::word(b"entity"),
    ];
    let mut rd = flags::Reader::new(FLAGS, args);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"unit",
                value: Some(v),
                ..
            }) => only = v.to_vec(),
            Ok(flags::Item::Flag {
                name: b"all",
                value: None,
                ..
            }) => all = true,
            Ok(flags::Item::Flag {
                name: b"type",
                value: Some(v),
                ..
            }) => etype = v.to_vec(),
            Ok(flags::Item::Flag {
                name: b"mode",
                value: Some(v),
                ..
            }) => mode = v.to_vec(),
            Ok(flags::Item::Flag {
                name: b"limit",
                value: Some(v),
                ..
            }) => limit = v.to_vec(),
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => json = true,
            Ok(flags::Item::Flag {
                name: b"entity", ..
            }) => {
                return refuse(b"--entity is retired: use --type=<type> (ctx unit search \"<query>\" --type=<type>)");
            }
            Ok(flags::Item::Short(s)) if s == b"-l" => {
                return refuse(b"-l is retired: use --limit=N");
            }
            Ok(flags::Item::Short(s)) => {
                return refuse(&wire::cat(&[
                    b"unknown option '",
                    s,
                    b"' (the --flag=value forms: --unit=, --all, --type=, --mode=, --limit=, and --json)",
                ]));
            }
            Ok(flags::Item::Word(w)) => {
                if query.is_some() {
                    return refuse(
                        b"the unit is a flag now: ctx unit search \"<query>\" --unit=<unit>",
                    );
                }
                query = Some(w.to_vec());
            }
            Err(raw) => {
                return refuse(&wire::cat(&[
                    b"unknown option '",
                    raw,
                    b"' (the --flag=value forms: --unit=, --all, --type=, --mode=, --limit=, and --json)",
                ]));
            }
            Ok(flags::Item::Flag { .. }) => {}
        }
    }
    let Some(query) = query else {
        return refuse(b"a query is required: ctx unit search \"<query>\"");
    };
    if query.contains(&b'\r') {
        line(b"ERROR: embedded carriage return in a field value (the dialect is LF)");
        return 1;
    }
    if query.contains(&b'\n') {
        line(b"ERROR: embedded newline in query (one line)");
        return 1;
    }
    if query.iter().all(|&c| c == b' ' || c == b'\t') {
        line(b"search.query: error: empty query (ERR_INVALID_ARGUMENT)");
        return 1;
    }
    if all && !only.is_empty() {
        return refuse(b"--all and --unit=<unit> contradict each other");
    }
    if !only.is_empty() && !wire::slug_ok(&only) {
        line(&wire::cat(&[
            b"search: error: malformed unit '",
            &only,
            b"' (ERR_INVALID_ARGUMENT)",
        ]));
        return 1;
    }
    if limit.is_empty() || !limit.iter().all(u8::is_ascii_digit) || limit[0] == b'0' {
        return refuse(&wire::cat(&[
            b"--limit takes a positive whole number: '",
            &limit,
            b"'",
        ]));
    }
    let fanout = std::env::var_os("CTX_SEARCH_FANOUT")
        .map(|v| v == "1")
        .unwrap_or(false);
    let mut none = false;
    match etype.as_slice() {
        b"" | b"all" | b"session" | b"task" | b"entry" | b"finding" | b"lane" | b"lane_entry" => {}
        other => {
            if !fanout {
                return refuse(&wire::cat(&[
                    b"unknown type '",
                    other,
                    b"' (task, entry, finding, lane, lane_entry, session, all)",
                ]));
            }
            none = true;
        }
    }
    if mode.is_empty()
        || !mode[0].is_ascii_lowercase()
        || !mode
            .iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
    {
        return refuse(&wire::cat(&[b"malformed mode '", &mode, b"'"]));
    }
    if !wire::utf8_ok(&query) {
        line(b"search: error: query is not valid UTF-8 (ERR_INVALID_ARGUMENT)");
        return 1;
    }
    if mode != b"exact" {
        if fanout {
            let ok = modes(root).contains(&mode);
            if !ok {
                mode = b"exact".to_vec();
            }
        } else {
            line(&wire::cat(&[
                b"search.query: error: mode '",
                &mode,
                b"' is not supported; answerable modes: exact (ERR_CAPABILITY_UNSUPPORTED)",
            ]));
            return 1;
        }
    }
    let a = wire::call(root, b"session.active", &only, &[], HashMap::new());
    if a.rc != 0 {
        return wire::through(&a);
    }
    if let Err(rc) = context_ok(&a) {
        return rc;
    }
    let mut units = units_of(&a.out);
    units.sort();
    let mut scope: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    if !only.is_empty() {
        match units.iter().find(|(u, _)| u == &only) {
            Some((_, s)) => scope.push((only.clone(), s.clone())),
            None => scope.push((only.clone(), Vec::new())),
        }
    } else if all {
        scope = units;
    } else {
        scope = units.into_iter().filter(|(_, s)| s == b"ACTIVE").collect();
    }
    if none {
        scope.clear();
    }
    let mut merged: Vec<u8> = Vec::new();
    for (u, s) in &scope {
        let ans = match unit_search(root, u, &query, &mode) {
            Ok(a) => a,
            Err(rc) => return rc,
        };
        merged.extend_from_slice(&wire::cat(&[b"@unit\t", u, b"\t", s, b"\n"]));
        match ctx_storage::json::flatten(&ans) {
            Ok(flat) => merged.extend_from_slice(&flat),
            Err(e) => {
                line(&wire::cat(&[b"json.awk: error: ", &e]));
                return 2;
            }
        }
    }
    let answer = rows(&merged, &query, &mode, &limit, &etype, fanout);
    if json {
        return wire::ok(&a, &answer);
    }
    let inp = Inputs {
        view: b"search".to_vec(),
        query: query.clone(),
        ..Inputs::default()
    };
    match wire::view(&answer, &inp) {
        Ok(r) => {
            if r.rc != 0 {
                let _ = std::io::stderr().write_all(&r.err);
                return r.rc;
            }
            wire::ok(&a, &r.out)
        }
        Err(rc) => rc,
    }
}

fn context_ok(a: &wire::Answer) -> Result<(), i32> {
    if a.rc != 0 {
        Err(wire::through(a))
    } else {
        Ok(())
    }
}

/// The mode names the storage resolver's registry answers, one per line.
fn modes(root: &[u8]) -> Vec<Vec<u8>> {
    let r = placed(&[root, b"/.contexture/storage/scripts/driver-resolver"].concat());
    if !ctx_storage::sys::is_file(&r) {
        return Vec::new();
    }
    let mut c = Command::new(path_of(&r));
    ctx_storage::entry::child(&mut c);
    let out = c
        .arg("modes")
        .current_dir(path_of(root))
        .stdin(Stdio::null())
        .output();
    match out {
        Ok(o) => o
            .stdout
            .split(|&c| c == b'\n')
            .filter(|l| !l.is_empty())
            .map(|l| l.split(|&c| c == b'\t').next().unwrap_or_default().to_vec())
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// The units and their status, from the active listing's answer.
fn units_of(answer: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)> {
    let flat = ctx_storage::json::flatten(answer).unwrap_or_default();
    let f = ctx_record::views::Flat::new(&flat);
    let mut v = Vec::new();
    let mut i = 1;
    loop {
        let p = [b"units.", i.to_string().as_bytes()].concat();
        let u = f.field(&wire::cat(&[&p[..], b".unit"]));
        if u.is_empty() {
            break;
        }
        v.push((u, f.field(&wire::cat(&[&p[..], b".status"]))));
        i += 1;
    }
    v
}

/// One unit's search answer, the record data program run as a child of this binary.
fn unit_search(root: &[u8], unit: &[u8], query: &[u8], mode: &[u8]) -> Result<Vec<u8>, i32> {
    let data = placed(&[root, b"/.contexture/modules/unit/scripts/data"].concat());
    if !ctx_storage::sys::is_file(&data) {
        line(b"search: error: the unit module data script is not installed (ERR_DRIVER_NOT_FOUND)");
        return Err(2);
    }
    let mut c = Command::new(path_of(&data));
    c.arg("search.query")
        .arg(path_of(unit))
        .arg("--limit=0")
        .arg(path_of(&wire::cat(&[b"--mode=", mode])));
    c.current_dir(path_of(root))
        .env("CTX_ROOT", path_of(root))
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    ctx_storage::entry::child(&mut c);
    let mut child = match c.spawn() {
        Ok(c) => c,
        Err(e) => {
            line(&wire::cat(&[b"search: error: ", e.to_string().as_bytes()]));
            return Err(2);
        }
    };
    let payload = wire::cat(&[b"query=", &payload_escape(query), b"\n"]);
    if let Some(mut si) = child.stdin.take() {
        let _ = si.write_all(&payload);
    }
    let out = match child.wait_with_output() {
        Ok(o) => o,
        Err(e) => {
            line(&wire::cat(&[b"search: error: ", e.to_string().as_bytes()]));
            return Err(2);
        }
    };
    if !out.status.success() {
        let _ = std::io::stderr().write_all(&out.stderr);
        return Err(out.status.code().unwrap_or(2));
    }
    Ok(out.stdout)
}

fn payload_escape(v: &[u8]) -> Vec<u8> {
    let mut o = Vec::new();
    for &c in v {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'\n' => o.extend_from_slice(b"\\n"),
            b'\t' => o.extend_from_slice(b"\\t"),
            b'\r' => o.extend_from_slice(b"\\r"),
            c => o.push(c),
        }
    }
    o
}

/// One unit's rows as search-rows.awk built them, merged in the units' order.
fn rows(
    merged: &[u8],
    query: &[u8],
    mode: &[u8],
    limit: &[u8],
    etype: &[u8],
    fanout: bool,
) -> Vec<u8> {
    let filter: &[u8] = if etype == b"all" { b"" } else { etype };
    let limit: usize = String::from_utf8_lossy(limit).parse().unwrap_or(0);
    let mut out_rows: Vec<Vec<u8>> = Vec::new();
    let mut unit = Vec::new();
    let mut status = Vec::new();
    let mut res: HashMap<usize, HashMap<Vec<u8>, Vec<u8>>> = HashMap::new();
    let mut max = 0;
    let flush = |unit: &[u8],
                 status: &[u8],
                 res: &mut HashMap<usize, HashMap<Vec<u8>, Vec<u8>>>,
                 max: &mut usize,
                 out_rows: &mut Vec<Vec<u8>>| {
        for i in 1..=*max {
            let Some(r) = res.get(&i) else { continue };
            let ty = r
                .get(b"entity_type".as_slice())
                .cloned()
                .unwrap_or_default();
            let id = r.get(b"entity_id".as_slice()).cloned().unwrap_or_default();
            let sec = r.get(b"section".as_slice()).cloned().unwrap_or_default();
            let snip = r.get(b"snippet".as_slice()).cloned().unwrap_or_default();
            if !filter.is_empty() && ty != filter {
                continue;
            }
            if ty == b"task" || ty == b"entry" || ty == b"finding" {
                let path = wire::cat(&[unit, b"/", &ty, b"/", &id]);
                out_rows.push(row(
                    &container(unit, &sec, b""),
                    &ty,
                    &id,
                    &wire::cat(&[b"unit#", &path]),
                    &snip,
                    &wire::cat(&[b"ctx unit get ", &path]),
                    status,
                ));
            } else if ty == b"lane" && (sec == b"lane_recipe" || sec == b"lane_report") {
                let art: &[u8] = if sec == b"lane_recipe" {
                    b"recipe"
                } else {
                    b"report"
                };
                let path = wire::cat(&[unit, b"/lane/", &id, b"/", art]);
                out_rows.push(row(
                    &container(unit, &sec, &id),
                    &ty,
                    &wire::cat(&[&id, b"/", art]),
                    &wire::cat(&[b"unit#", &path]),
                    &snip,
                    &wire::cat(&[b"ctx unit get ", &path]),
                    status,
                ));
            } else if fanout {
                continue;
            } else if ty == b"lane_entry" {
                let lane = id.split(|&c| c == b'/').next().unwrap_or_default().to_vec();
                let slug = if id.len() > lane.len() {
                    &id[lane.len() + 1..]
                } else {
                    b""
                };
                let path = wire::cat(&[unit, b"/lane/", &lane, b"/journal/", slug]);
                out_rows.push(row(
                    &container(unit, &sec, &lane),
                    &ty,
                    &wire::cat(&[&lane, b"/journal/", slug]),
                    &wire::cat(&[b"unit#", &path]),
                    &snip,
                    &wire::cat(&[b"ctx unit get ", &path]),
                    status,
                ));
            } else if ty == b"lane" {
                out_rows.push(row(
                    &container(unit, &sec, &id),
                    &ty,
                    &id,
                    b"",
                    &snip,
                    &wire::cat(&[b"ctx lane show ", unit, b" ", &id, b" journal"]),
                    status,
                ));
            } else {
                out_rows.push(row(
                    &container(unit, &sec, b""),
                    &ty,
                    unit,
                    b"",
                    &snip,
                    &wire::cat(&[b"ctx unit load ", unit]),
                    status,
                ));
            }
        }
        res.clear();
        *max = 0;
    };
    for l in merged.split(|&c| c == b'\n') {
        if let Some(u) = l.strip_prefix(b"@unit\t") {
            if !unit.is_empty() || !res.is_empty() {
                flush(&unit, &status, &mut res, &mut max, &mut out_rows);
            }
            let mut it = u.split(|&c| c == b'\t');
            unit = it.next().unwrap_or_default().to_vec();
            status = it.next().unwrap_or_default().to_vec();
            continue;
        }
        let Some(eq) = l.iter().position(|&c| c == b'=') else {
            continue;
        };
        let path = &l[..eq];
        let Some(rest) = path.strip_prefix(b"results.") else {
            continue;
        };
        let Some(dot) = rest.iter().position(|&c| c == b'.') else {
            continue;
        };
        let Ok(i) = String::from_utf8_lossy(&rest[..dot]).parse::<usize>() else {
            continue;
        };
        let field = &rest[dot + 1..];
        if !matches!(
            field,
            b"entity_type" | b"entity_id" | b"section" | b"snippet"
        ) {
            continue;
        }
        max = max.max(i);
        res.entry(i)
            .or_default()
            .insert(field.to_vec(), pdec(&l[eq + 1..]));
    }
    if !unit.is_empty() || !res.is_empty() {
        flush(&unit, &status, &mut res, &mut max, &mut out_rows);
    }
    let total = out_rows.len();
    let shown = if limit > 0 && total > limit {
        limit
    } else {
        total
    };
    let mut o = wire::cat(&[
        b"{\"query\":",
        &jstr(query),
        b",\"mode\":",
        &jstr(mode),
        b",\"total\":",
        total.to_string().as_bytes(),
        b",\"rows\":[",
    ]);
    for (i, r) in out_rows.iter().take(shown).enumerate() {
        if i > 0 {
            o.push(b',');
        }
        o.extend_from_slice(r);
    }
    o.extend_from_slice(b"]}\n");
    o
}

fn container(unit: &[u8], sec: &[u8], lane: &[u8]) -> Vec<u8> {
    if !lane.is_empty() && sec.starts_with(b"lane_") {
        return wire::cat(&[unit, b"/lane/", lane, b"/", &sec[5..]]);
    }
    if matches!(sec, b"backlog" | b"knowledge" | b"journal") {
        return wire::cat(&[unit, b"/", sec]);
    }
    unit.to_vec()
}

fn row(
    cont: &[u8],
    ty: &[u8],
    id: &[u8],
    addr: &[u8],
    snip: &[u8],
    read: &[u8],
    status: &[u8],
) -> Vec<u8> {
    let mut o = wire::cat(&[
        b"{\"module\":\"unit\",\"container\":",
        &jstr(cont),
        b",\"type\":",
        &jstr(ty),
        b",\"id\":",
        &jstr(id),
    ]);
    if !addr.is_empty() {
        o.extend_from_slice(&wire::cat(&[b",\"address\":", &jstr(addr)]));
    }
    o.extend_from_slice(&wire::cat(&[
        b",\"snippet\":",
        &jstr(snip),
        b",\"read\":",
        &jstr(read),
    ]));
    if status == b"CLOSED" {
        o.extend_from_slice(b",\"label\":\"closed\"");
    }
    o.push(b'}');
    o
}

fn jstr(v: &[u8]) -> Vec<u8> {
    wire::cat(&[b"\"", &wire::jesc_rows(v), b"\""])
}

/// The payload escape decoded.
fn pdec(v: &[u8]) -> Vec<u8> {
    if !v.contains(&b'\\') {
        return v.to_vec();
    }
    let mut o = Vec::new();
    let mut i = 0;
    while i < v.len() {
        if v[i] == b'\\' {
            match v.get(i + 1) {
                Some(b'n') => {
                    o.push(b'\n');
                    i += 2;
                }
                Some(b't') => {
                    o.push(b'\t');
                    i += 2;
                }
                Some(b'r') => {
                    o.push(b'\r');
                    i += 2;
                }
                Some(b'\\') => {
                    o.push(b'\\');
                    i += 2;
                }
                _ => {
                    o.push(v[i]);
                    i += 1;
                }
            }
            continue;
        }
        o.push(v[i]);
        i += 1;
    }
    o
}
