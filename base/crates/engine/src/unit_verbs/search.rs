//! ctx unit search: the record entities of the active units, one unit, or every unit, in the
//! shared search syntax, its rows merged in the board's unit order. The app parses the flags, the
//! core decides the scope and asks each unit's module search through the loop, and this file
//! makes today's rows, their view, and the exit code.

use std::process::{Command, Stdio};

use ctx_core::contract::Answer;
use ctx_core::job::{Caller, Job, RecordFlag, RecordJob, Search};
use ctx_storage::flags;
use ctx_storage::sys::{path_of, placed};

use crate::stream::Output;
use crate::views::Inputs;

use super::records_wire;
use super::wire::{self, line};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if records_wire::record_world(inputs) {
        return record_search(inputs, args, sink);
    }
    legacy_run(inputs, args, sink)
}

/// On a record-shaped drawer `ctx unit search` asks the core's RecordSearch over the records,
/// keeping today's spelling: the query first with --unit, --all, --type, --mode, --limit, --json.
fn record_search(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let usage = |sink: &mut Output| -> i32 {
        wire::usage(
            &[
                b"usage: ctx unit search \"<query>\" [--unit=<unit>] [--all] [--type=<type>] [--mode=<mode>] [--limit=N] [--json]",
                b"searches the record entities (scopes, notes, waits, findings, lanes) of the active units, one unit, or every unit",
                b"options:",
                b"  --unit=<unit>       one unit, closed ones included",
                b"  --all               every unit, closed ones included",
                b"  --type=<type>       one entity type (scope, note, wait, finding, entry, lane, journal, all)",
                b"  --mode=<mode>       exact, the one mode (the default)",
                b"  --limit=N           the rows shown, a positive whole number (default 20)",
                b"  --json              the answer {query, mode, total, rows}",
            ],
            sink,
        )
    };
    if args.is_empty() {
        return usage(sink);
    }
    let problem = |m: &[u8], sink: &mut Output| -> i32 {
        sink.err(&wire::cat(&[
            b"refused: search: ",
            m,
            b"; read the shared search syntax in ctx unit help search\n",
        ]));
        1
    };
    const VALUE_FLAGS: &[&[u8]] = &[b"unit", b"type", b"mode", b"limit"];
    let mut operands: Vec<Vec<u8>> = Vec::new();
    let mut parsed_flags: Vec<RecordFlag> = Vec::new();
    let mut json = false;
    for raw in args {
        match flags::classify(raw) {
            flags::Kind::Word(w) => operands.push(w.to_vec()),
            flags::Kind::Short(s) => {
                if s == b"-l" {
                    return problem(b"-l is retired: use --limit=N", sink);
                }
                let mut m = b"unknown flag ".to_vec();
                m.extend_from_slice(s);
                return problem(&m, sink);
            }
            flags::Kind::Flag { name, value } => {
                if name == b"entity" {
                    parsed_flags.push(RecordFlag {
                        name: name.to_vec(),
                        value: value.map(<[u8]>::to_vec),
                    });
                    continue;
                }
                if VALUE_FLAGS.contains(&name) {
                    parsed_flags.push(RecordFlag {
                        name: name.to_vec(),
                        value: value.map(<[u8]>::to_vec),
                    });
                    continue;
                }
                if name == b"all" && value.is_none() {
                    parsed_flags.push(RecordFlag {
                        name: b"all".to_vec(),
                        value: None,
                    });
                    continue;
                }
                if name == b"json" && value.is_none() {
                    json = true;
                    parsed_flags.push(RecordFlag {
                        name: b"json".to_vec(),
                        value: None,
                    });
                    continue;
                }
                let mut m = b"unknown flag --".to_vec();
                m.extend_from_slice(name);
                return problem(&m, sink);
            }
        }
    }
    let job = Job::RecordSearch(RecordJob {
        caller: Caller::default(),
        operands,
        flags: parsed_flags,
        stdin: Vec::new(),
        now: inputs.now.clone(),
        today: inputs.date.clone(),
        lane: None,
        json,
    });
    let run = records_wire::run(inputs, &job);
    records_wire::finish(run, inputs, sink)
}

fn legacy_run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let root = &inputs.root[..];
    let usage = |rc: i32, sink: &mut Output| -> i32 {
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
        ], sink) + rc
    };
    if args.is_empty() {
        return usage(0, sink);
    }
    let refuse = |m: &[u8], sink: &mut Output| -> i32 {
        line(
            &wire::cat(&[b"search: error: ", m, b" (ERR_INVALID_ARGUMENT)"]),
            sink,
        );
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
                return refuse(b"--entity is retired: use --type=<type> (ctx unit search \"<query>\" --type=<type>)", sink);
            }
            Ok(flags::Item::Short(s)) if s == b"-l" => {
                return refuse(b"-l is retired: use --limit=N", sink);
            }
            Ok(flags::Item::Short(s)) => {
                return refuse(&wire::cat(&[
                    b"unknown option '",
                    s,
                    b"' (the --flag=value forms: --unit=, --all, --type=, --mode=, --limit=, and --json)",
                ]), sink);
            }
            Ok(flags::Item::Word(w)) => {
                if query.is_some() {
                    return refuse(
                        b"the unit is a flag now: ctx unit search \"<query>\" --unit=<unit>",
                        sink,
                    );
                }
                query = Some(w.to_vec());
            }
            Err(raw) => {
                return refuse(&wire::cat(&[
                    b"unknown option '",
                    raw,
                    b"' (the --flag=value forms: --unit=, --all, --type=, --mode=, --limit=, and --json)",
                ]), sink);
            }
            Ok(flags::Item::Flag { .. }) => {}
        }
    }
    let Some(query) = query else {
        return refuse(b"a query is required: ctx unit search \"<query>\"", sink);
    };
    if query.contains(&b'\r') {
        line(
            b"ERROR: embedded carriage return in a field value (the dialect is LF)",
            sink,
        );
        return 1;
    }
    if query.contains(&b'\n') {
        line(b"ERROR: embedded newline in query (one line)", sink);
        return 1;
    }
    if query.iter().all(|&c| c == b' ' || c == b'\t') {
        line(
            b"search.query: error: empty query (ERR_INVALID_ARGUMENT)",
            sink,
        );
        return 1;
    }
    if all && !only.is_empty() {
        return refuse(b"--all and --unit=<unit> contradict each other", sink);
    }
    if !only.is_empty() && !wire::slug_ok(&only) {
        line(
            &wire::cat(&[
                b"search: error: malformed unit '",
                &only,
                b"' (ERR_INVALID_ARGUMENT)",
            ]),
            sink,
        );
        return 1;
    }
    if limit.is_empty() || !limit.iter().all(u8::is_ascii_digit) || limit[0] == b'0' {
        return refuse(
            &wire::cat(&[b"--limit takes a positive whole number: '", &limit, b"'"]),
            sink,
        );
    }
    let fanout = std::env::var_os("CTX_SEARCH_FANOUT")
        .map(|v| v == "1")
        .unwrap_or(false);
    match etype.as_slice() {
        b"" | b"all" | b"session" | b"task" | b"entry" | b"finding" | b"lane" | b"lane_entry" => {}
        other => {
            if !fanout {
                return refuse(
                    &wire::cat(&[
                        b"unknown type '",
                        other,
                        b"' (task, entry, finding, lane, lane_entry, session, all)",
                    ]),
                    sink,
                );
            }
        }
    }
    if mode.is_empty()
        || !mode[0].is_ascii_lowercase()
        || !mode
            .iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
    {
        return refuse(&wire::cat(&[b"malformed mode '", &mode, b"'"]), sink);
    }
    if !wire::utf8_ok(&query) {
        line(
            b"search: error: query is not valid UTF-8 (ERR_INVALID_ARGUMENT)",
            sink,
        );
        return 1;
    }
    if mode != b"exact" {
        if fanout {
            let ok = modes(root).contains(&mode);
            if !ok {
                mode = b"exact".to_vec();
            }
        } else {
            line(
                &wire::cat(&[
                    b"search.query: error: mode '",
                    &mode,
                    b"' is not supported; answerable modes: exact (ERR_CAPABILITY_UNSUPPORTED)",
                ]),
                sink,
            );
            return 1;
        }
    }
    let job = Job::Search(Search {
        caller: Caller::default(),
        query: query.clone(),
        unit: only.clone(),
        all,
        etype: etype.clone(),
        mode: mode.clone(),
        limit: limit.clone(),
        fanout,
    });
    let (body, notice) = match wire::job(inputs, &job) {
        wire::Ran::Answered { answer, notice } => {
            let Answer::Searched { wire, failure } = *answer else {
                return 2;
            };
            if let Some(f) = failure {
                sink.err(&f.line);
                return f.code;
            }
            let Some(body) = wire else { return 2 };
            (body, notice)
        }
        wire::Ran::Refused(r) => return wire::refused(&r, sink),
        wire::Ran::Failed { rc, err } => {
            sink.err(&err);
            return rc;
        }
    };
    if json {
        wire::out(&body, sink);
        wire::out(b"\n", sink);
        sink.err(&wire::warning(notice));
        return 0;
    }
    let inp = Inputs {
        view: b"search".to_vec(),
        query,
        ..Inputs::default()
    };
    match wire::view(&body, &inp, sink) {
        Ok(r) => {
            if r.rc != 0 {
                sink.err(&r.err);
                return r.rc;
            }
            wire::out(&r.out, sink);
            sink.err(&wire::warning(notice));
            0
        }
        Err(rc) => rc,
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
