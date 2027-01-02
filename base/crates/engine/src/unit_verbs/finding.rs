//! ctx unit finding: the knowledge's four writes and its two reads. The app parses today's
//! arguments and makes today's refusals, the pure core decides the knowledge's write, the shared
//! loop fetches, takes the turn, lands, and gives it back, and this file makes today's bytes: the
//! one verb line or the JSON answer, then the deprecated-root warning. The two reads answer through
//! the same core and loop, taking no turn.

use crate::stream::Output;
use crate::views;
use ctx_core::contract::Notice;
use ctx_core::job::{
    Caller, FindingAdd, FindingDrop, FindingList, FindingShow, FindingSupersede, FindingUpdate,
    Job, Refs,
};
use ctx_loop::store::Store;
use ctx_loop::{Loop, Outcome};
use ctx_record::refusal::{self, Form};
use ctx_storage::flags;

use super::alias;
use super::refs_wire;
use super::wire::{self, cat, line, out, unknown};
use super::write_wire::{self, Payload};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let Some(sub) = args.first() else {
        return wire::usage(
            &[
                b"usage: ctx unit finding <subcommand> <unit> [args...]",
                b"subcommands: settle, replace, withdraw, update, add, show, supersede, drop, list",
            ],
            sink,
        );
    };
    let rest = &args[1..];
    // the moved writes own the signal cleanup: the loop registers the turn it holds and this
    // handler removes it before the process ends by the signal, as the record engine's Work did
    crate::signals::arm();
    match sub.as_slice() {
        b"settle" => record_settle(inputs, rest, sink),
        b"replace" => record_replace(inputs, rest, sink),
        b"withdraw" => record_withdraw(inputs, rest, sink),
        b"update" => {
            let unit = rest.first().map(Vec::as_slice).unwrap_or(b"");
            if super::records_wire::unit_takes_records(inputs, unit) {
                record_update(inputs, rest, sink)
            } else {
                update(inputs, rest, sink)
            }
        }
        b"add" => {
            let unit = rest.first().map(Vec::as_slice).unwrap_or(b"");
            if super::records_wire::unit_takes_records(inputs, unit) {
                alias_add(inputs, rest, sink)
            } else {
                add(inputs, rest, sink)
            }
        }
        b"show" => {
            let unit = rest.first().map(Vec::as_slice).unwrap_or(b"");
            if super::records_wire::unit_takes_records(inputs, unit) {
                alias_show(inputs, rest, sink)
            } else {
                show(inputs, rest, sink)
            }
        }
        b"supersede" => {
            let unit = rest.first().map(Vec::as_slice).unwrap_or(b"");
            if super::records_wire::unit_takes_records(inputs, unit) {
                alias_supersede(inputs, rest, sink)
            } else {
                supersede(inputs, rest, sink)
            }
        }
        b"drop" => {
            let unit = rest.first().map(Vec::as_slice).unwrap_or(b"");
            if super::records_wire::unit_takes_records(inputs, unit) {
                alias_drop(inputs, rest, sink)
            } else {
                drop(inputs, rest, sink)
            }
        }
        b"list" => {
            let unit = rest.first().map(Vec::as_slice).unwrap_or(b"");
            if super::records_wire::unit_takes_records(inputs, unit) {
                alias_list(inputs, rest, sink)
            } else {
                list(inputs, rest, sink)
            }
        }
        // dispatch refuses an unknown word first, so only a dash first argument reaches this
        // arm: it is no subcommand slot, and the shell answered it with this line
        other if other.first() == Some(&b'-') => {
            line(
                &cat(&[
                    b"finding: error: unknown subcommand '",
                    other,
                    b"' (settle, replace, withdraw, update, add, show, supersede, drop, list) (ERR_INVALID_ARGUMENT)",
                ]),
                sink,
            );
            1
        }
        _ => 1,
    }
}

const RECORD_SETTLE_USAGE: &[u8] = b"Usage: ctx unit finding settle <unit> <NAME> --statement=\"...\" [--reason=\"<why>\"] [--digests=<note|address>...] [--ruled-out=\"...\"] [--details=\"...\"] [--said-by=human|<name>] [--in=<scope>] [--ref=<address>]... [--rhythm=\"<name> <N> <GATE>\"]";
const RECORD_REPLACE_USAGE: &[u8] = b"Usage: ctx unit finding replace <unit> <NAME> --replaces=<NAME>[,<NAME>...] --statement=\"...\" [--reason=\"<why>\"] [--digests=<note|address>...] [--ruled-out=\"...\"] [--details=\"...\"] [--said-by=human|<name>] [--in=<scope>] [--ref=<address>]... [--rhythm=\"<name> <N> <GATE>\"]";
const RECORD_WITHDRAW_USAGE: &[u8] = b"Usage: ctx unit finding withdraw <unit> <NAME> --why=\"...\" [--rhythm=\"<name> <N> <GATE>\"]";
const RECORD_UPDATE_USAGE: &[u8] = b"Usage: ctx unit finding update <unit> <NAME> --part=<part> (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed=\"<why>\" | --wrong=\"<why>\") (set-only parts take --set alone: settled_in, digests) [--rhythm=\"<name> <N> <GATE>\"]";

fn record_settle(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[flags::Flag] = &[
        super::records_wire::value(b"statement"),
        super::records_wire::value(b"reason"),
        super::records_wire::value(b"ruled-out"),
        super::records_wire::value(b"details"),
        super::records_wire::value(b"said-by"),
        super::records_wire::value(b"in"),
        super::records_wire::value(b"digests"),
        super::records_wire::value(b"ref"),
        super::records_wire::value(b"rhythm"),
    ];
    let parsed = match super::records_wire::parse(args, FLAGS, b"finding settle", b"finding", sink)
    {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.len() != 2 {
        return wire::usage(&[RECORD_SETTLE_USAGE, b"help: ctx unit help"], sink);
    }
    let job = Job::RecordFindingSettle(super::records_wire::job(inputs, parsed, None, false));
    let run = super::records_wire::run(inputs, &job);
    super::records_wire::finish(run, inputs, sink)
}

fn record_replace(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[flags::Flag] = &[
        super::records_wire::value(b"replaces"),
        super::records_wire::value(b"statement"),
        super::records_wire::value(b"reason"),
        super::records_wire::value(b"ruled-out"),
        super::records_wire::value(b"details"),
        super::records_wire::value(b"said-by"),
        super::records_wire::value(b"in"),
        super::records_wire::value(b"digests"),
        super::records_wire::value(b"ref"),
        super::records_wire::value(b"rhythm"),
    ];
    let parsed = match super::records_wire::parse(args, FLAGS, b"finding replace", b"finding", sink)
    {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.len() != 2 {
        return wire::usage(&[RECORD_REPLACE_USAGE, b"help: ctx unit help"], sink);
    }
    let job = Job::RecordFindingReplace(super::records_wire::job(inputs, parsed, None, false));
    let run = super::records_wire::run(inputs, &job);
    super::records_wire::finish(run, inputs, sink)
}

fn record_withdraw(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[flags::Flag] = &[
        super::records_wire::value(b"why"),
        super::records_wire::value(b"rhythm"),
    ];
    let parsed =
        match super::records_wire::parse(args, FLAGS, b"finding withdraw", b"finding", sink) {
            Ok(p) => p,
            Err(rc) => return rc,
        };
    if parsed.operands.len() != 2 {
        return wire::usage(&[RECORD_WITHDRAW_USAGE, b"help: ctx unit help"], sink);
    }
    let job = Job::RecordFindingWithdraw(super::records_wire::job(inputs, parsed, None, false));
    let run = super::records_wire::run(inputs, &job);
    super::records_wire::finish(run, inputs, sink)
}

fn record_update(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[flags::Flag] = &[
        super::records_wire::value(b"part"),
        super::records_wire::value(b"replace"),
        super::records_wire::value(b"with"),
        super::records_wire::value(b"add"),
        super::records_wire::value(b"set"),
        super::records_wire::value(b"changed"),
        super::records_wire::value(b"wrong"),
        super::records_wire::value(b"summary"),
        super::records_wire::value(b"ref"),
        super::records_wire::value(b"rhythm"),
        super::records_wire::word(b"json"),
    ];
    let mut operands: Vec<Vec<u8>> = Vec::new();
    let mut flags_in: Vec<ctx_core::job::RecordFlag> = Vec::new();
    let mut json = false;
    let mut rd = flags::Reader::new(FLAGS, args);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Word(w)) => operands.push(w.to_vec()),
            Ok(flags::Item::Flag { name, value, .. }) => {
                if name == b"json" && value.is_none() {
                    json = true;
                    continue;
                }
                flags_in.push(ctx_core::job::RecordFlag {
                    name: name.to_vec(),
                    value: value.map(<[u8]>::to_vec),
                });
            }
            Ok(flags::Item::Short(b"-s")) => {
                if let Some(v) = rd.raw() {
                    flags_in.push(alias::value_flag(b"summary", v));
                }
            }
            Ok(flags::Item::Short(b"-r")) => {
                if let Some(v) = rd.raw() {
                    flags_in.push(alias::value_flag(b"ref", v));
                }
            }
            Ok(flags::Item::Short(s)) => return records_wire_unknown(b"finding update", s, sink),
            Err(raw) => return records_wire_unknown(b"finding update", raw, sink),
        }
    }
    if operands.len() != 2 {
        return wire::usage(&[RECORD_UPDATE_USAGE, b"help: ctx unit help"], sink);
    }
    let unit = operands[0].clone();
    let name = operands[1].clone();
    let summary: Option<Vec<u8>> = flags_in
        .iter()
        .rev()
        .find(|f| f.name.as_slice() == b"summary")
        .and_then(|f| f.value.clone());
    let refs: Vec<Vec<u8>> = flags_in
        .iter()
        .filter(|f| f.name.as_slice() == b"ref")
        .filter_map(|f| f.value.clone())
        .filter(|v| !v.is_empty())
        .collect();
    let rhythm: Option<Vec<u8>> = flags_in
        .iter()
        .rev()
        .find(|f| f.name.as_slice() == b"rhythm")
        .and_then(|f| f.value.clone());
    let new_names: [&[u8]; 7] = [
        b"part", b"changed", b"wrong", b"replace", b"with", b"add", b"set",
    ];
    let new_present = flags_in
        .iter()
        .any(|f| new_names.contains(&f.name.as_slice()));
    let old_present = flags_in
        .iter()
        .any(|f| f.name.as_slice() == b"summary" || f.name.as_slice() == b"ref");
    if !new_present && !old_present {
        line(
            b"finding update: error: no field to update (give --summary or --ref) (ERR_INVALID_ARGUMENT)",
            sink,
        );
        return 1;
    }
    let mut old_parts: Vec<(&[u8], Vec<u8>)> = Vec::new();
    if let Some(s) = summary.as_ref().filter(|s| !s.is_empty()) {
        old_parts.push((b"statement", s.clone()));
    }
    if !refs.is_empty() {
        old_parts.push((b"refs", refs.join(&b","[..])));
    }
    if old_present && old_parts.is_empty() {
        line(
            b"finding update: error: no field to update (give --summary or --ref) (ERR_INVALID_ARGUMENT)",
            sink,
        );
        return 1;
    }
    let mut acts: Vec<ctx_core::job::JoinedAct> = Vec::new();
    for (part, value) in &old_parts {
        acts.push(ctx_core::job::JoinedAct {
            kind: ctx_core::job::JoinedKind::FindingUpdate,
            flags: vec![
                alias::value_flag(b"part", part),
                alias::value_flag(b"set", value),
                alias::not_said_flag(),
            ],
        });
    }
    if new_present {
        let new_flags: Vec<ctx_core::job::RecordFlag> = flags_in
            .iter()
            .filter(|f| {
                f.name.as_slice() != b"summary"
                    && f.name.as_slice() != b"ref"
                    && f.name.as_slice() != b"rhythm"
            })
            .cloned()
            .collect();
        acts.push(ctx_core::job::JoinedAct {
            kind: ctx_core::job::JoinedKind::FindingUpdate,
            flags: new_flags,
        });
    }
    let stored = ctx_core::unit_records::stored_finding_name(&name).unwrap_or_else(|| name.clone());
    let key = cat(&[&unit, b"/finding/", &stored]);
    let render = || {
        let rec = alias::read_record(inputs, &key).unwrap_or_default();
        alias::finding_answer_json(&unit, &stored, &name, &rec)
    };
    if acts.len() >= 2 {
        let mut base_flags: Vec<ctx_core::job::RecordFlag> = Vec::new();
        if let Some(r) = &rhythm {
            base_flags.push(alias::value_flag(b"rhythm", r));
        }
        let base = alias::job(inputs, vec![unit.clone(), name.clone()], base_flags, false);
        let job = Job::RecordFindingUpdateJoin(ctx_core::job::JoinedRecordJob { job: base, acts });
        return if json {
            alias::run_joined_json(inputs, &job, render, sink)
        } else {
            alias::run_joined(inputs, &job, sink)
        };
    }
    let Some(act) = acts.into_iter().next() else {
        line(
            b"finding update: error: no field to update (give --summary or --ref) (ERR_INVALID_ARGUMENT)",
            sink,
        );
        return 1;
    };
    let mut flags = act.flags;
    if let Some(r) = &rhythm {
        flags.push(alias::value_flag(b"rhythm", r));
    }
    let job = Job::RecordFindingUpdate(alias::job(
        inputs,
        vec![unit.clone(), name.clone()],
        flags,
        false,
    ));
    if json {
        alias::run_json(inputs, &job, render, sink)
    } else {
        alias::run(inputs, &job, sink)
    }
}

fn records_wire_unknown(act: &[u8], raw: &[u8], sink: &mut Output) -> i32 {
    alias::refused_line(
        sink,
        &cat(&[
            act,
            b": unknown option '",
            raw,
            b"'; check the flags (ctx unit help finding)",
        ]),
    )
}

struct AliasFindingFlags {
    summary: Vec<u8>,
    refs: Vec<Vec<u8>>,
    supersedes: Vec<u8>,
    rhythm: Option<Vec<u8>>,
    json: bool,
}

fn parse_alias_finding_flags(
    label: &[u8],
    rest: &[Vec<u8>],
    from: usize,
    supersedes_ok: bool,
    sink: &mut Output,
) -> Result<AliasFindingFlags, i32> {
    let mut f = AliasFindingFlags {
        summary: Vec::new(),
        refs: Vec::new(),
        supersedes: Vec::new(),
        rhythm: None,
        json: false,
    };
    const FLAGS: &[flags::Flag] = &[
        flags::value(b"summary"),
        flags::value(b"ref"),
        flags::value(b"supersedes"),
        flags::value(b"rhythm"),
        flags::word(b"json"),
        flags::word(b"active-only"),
    ];
    let mut rd = flags::Reader::new(FLAGS, &rest[from..]);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"summary",
                value: Some(v),
                ..
            }) => f.summary = v.to_vec(),
            Ok(flags::Item::Short(b"-s")) => {
                if let Some(v) = rd.raw() {
                    f.summary = v.to_vec();
                }
            }
            Ok(flags::Item::Flag {
                name: b"ref",
                value: Some(v),
                ..
            }) => f.refs.push(v.to_vec()),
            Ok(flags::Item::Short(b"-r")) => {
                if let Some(v) = rd.raw() {
                    f.refs.push(v.to_vec());
                }
            }
            Ok(flags::Item::Flag {
                name: b"supersedes",
                value: Some(v),
                ..
            }) => {
                if !supersedes_ok {
                    return Err(unknown(label, b"--supersedes", sink));
                }
                f.supersedes = v.to_vec();
            }
            Ok(flags::Item::Flag {
                name: b"rhythm",
                value: Some(v),
                ..
            }) => f.rhythm = Some(v.to_vec()),
            Ok(flags::Item::Flag {
                name: b"json" | b"active-only",
                value: None,
                ..
            }) => f.json = true,
            Ok(flags::Item::Short(s)) => return Err(unknown(label, s, sink)),
            Ok(flags::Item::Word(w)) => return Err(unknown(label, w, sink)),
            Ok(flags::Item::Flag { raw, .. }) => return Err(unknown(label, raw, sink)),
            Err(raw) => return Err(unknown(label, raw, sink)),
        }
    }
    Ok(f)
}

fn alias_add(inputs: &crate::inputs::Inputs, rest: &[Vec<u8>], sink: &mut Output) -> i32 {
    let Some(unit) = rest.first() else {
        line(b"finding add: error: missing unit argument", sink);
        return 1;
    };
    if unit.first() == Some(&b'-') {
        return unknown(b"finding add", &alias::flag_name(unit), sink);
    }
    if wire::unit_ok(b"finding add", unit, sink) != 0 {
        return 1;
    }
    let mut i = 1;
    let mut name: Vec<u8> = Vec::new();
    if let Some(n) = rest.get(i).filter(|n| n.first() != Some(&b'-')) {
        name = n.clone();
        i += 1;
    }
    let f = match parse_alias_finding_flags(b"finding add", rest, i, true, sink) {
        Ok(f) => f,
        Err(rc) => return rc,
    };
    if name.is_empty() {
        line(b"finding add: error: missing finding name", sink);
        return 1;
    }
    if f.summary.is_empty() {
        line(
            b"finding add: error: missing required --summary parameter",
            sink,
        );
        return 1;
    }
    let mut flags = vec![alias::value_flag(b"statement", &f.summary)];
    for r in &f.refs {
        flags.push(alias::value_flag(b"ref", r));
    }
    if let Some(r) = &f.rhythm {
        flags.push(alias::value_flag(b"rhythm", r));
    }
    let job = if f.supersedes.is_empty() {
        flags.push(alias::not_said_flag());
        Job::RecordFindingSettle(alias::job(
            inputs,
            vec![unit.clone(), name.clone()],
            flags,
            false,
        ))
    } else {
        flags.push(alias::value_flag(b"replaces", &f.supersedes));
        flags.push(alias::not_said_flag());
        Job::RecordFindingReplace(alias::job(
            inputs,
            vec![unit.clone(), name.clone()],
            flags,
            false,
        ))
    };
    if f.json {
        let stored =
            ctx_core::unit_records::stored_finding_name(&name).unwrap_or_else(|| name.clone());
        let key = cat(&[unit, b"/finding/", &stored]);
        let render = || {
            let rec = alias::read_record(inputs, &key).unwrap_or_default();
            alias::finding_answer_json(unit, &stored, &name, &rec)
        };
        alias::run_json(inputs, &job, render, sink)
    } else {
        alias::run(inputs, &job, sink)
    }
}

fn alias_supersede(inputs: &crate::inputs::Inputs, rest: &[Vec<u8>], sink: &mut Output) -> i32 {
    let Some(unit) = rest.first() else {
        line(b"finding supersede: error: missing unit argument", sink);
        return 1;
    };
    if unit.first() == Some(&b'-') {
        return unknown(b"finding supersede", &alias::flag_name(unit), sink);
    }
    if wire::unit_ok(b"finding supersede", unit, sink) != 0 {
        return 1;
    }
    let Some(old_name) = rest.get(1) else {
        line(b"finding supersede: error: missing old finding name", sink);
        return 1;
    };
    if old_name.first() == Some(&b'-') {
        return unknown(b"finding supersede", &alias::flag_name(old_name), sink);
    }
    let Some(new_name) = rest.get(2) else {
        line(b"finding supersede: error: missing new finding name", sink);
        return 1;
    };
    if new_name.first() == Some(&b'-') {
        return unknown(b"finding supersede", &alias::flag_name(new_name), sink);
    }
    let f = match parse_alias_finding_flags(b"finding supersede", rest, 3, false, sink) {
        Ok(f) => f,
        Err(rc) => return rc,
    };
    if f.summary.is_empty() {
        line(
            b"finding supersede: error: missing required --summary parameter",
            sink,
        );
        return 1;
    }
    let mut flags = vec![
        alias::value_flag(b"replaces", old_name),
        alias::value_flag(b"statement", &f.summary),
    ];
    for r in &f.refs {
        flags.push(alias::value_flag(b"ref", r));
    }
    if let Some(r) = &f.rhythm {
        flags.push(alias::value_flag(b"rhythm", r));
    }
    flags.push(alias::not_said_flag());
    let job = Job::RecordFindingReplace(alias::job(
        inputs,
        vec![unit.clone(), new_name.clone()],
        flags,
        false,
    ));
    if f.json {
        let stored_new = ctx_core::unit_records::stored_finding_name(new_name)
            .unwrap_or_else(|| new_name.clone());
        let stored_old = resolved_finding_name(inputs, unit, old_name);
        let key = cat(&[unit, b"/finding/", &stored_new]);
        let render = || {
            let rec = alias::read_record(inputs, &key).unwrap_or_default();
            alias::finding_supersede_json(unit, &stored_old, &stored_new, new_name, &rec)
        };
        alias::run_json(inputs, &job, render, sink)
    } else {
        alias::run(inputs, &job, sink)
    }
}

fn alias_drop(inputs: &crate::inputs::Inputs, rest: &[Vec<u8>], sink: &mut Output) -> i32 {
    let Some(unit) = rest.first() else {
        line(b"finding drop: error: missing unit argument", sink);
        return 1;
    };
    if unit.first() == Some(&b'-') {
        return unknown(b"finding drop", &alias::flag_name(unit), sink);
    }
    if wire::unit_ok(b"finding drop", unit, sink) != 0 {
        return 1;
    }
    let Some(name) = rest.get(1) else {
        line(b"finding drop: error: missing finding name", sink);
        return 1;
    };
    if name.first() == Some(&b'-') {
        return unknown(b"finding drop", &alias::flag_name(name), sink);
    }
    let f = match parse_alias_finding_flags(b"finding drop", rest, 2, false, sink) {
        Ok(f) => f,
        Err(rc) => return rc,
    };
    let mut flags = vec![alias::not_said_flag()];
    if let Some(r) = &f.rhythm {
        flags.push(alias::value_flag(b"rhythm", r));
    }
    let job = Job::RecordFindingWithdraw(alias::job(
        inputs,
        vec![unit.clone(), name.clone()],
        flags,
        false,
    ));
    if f.json {
        let stored =
            ctx_core::unit_records::stored_finding_name(name).unwrap_or_else(|| name.clone());
        let json_body = alias::finding_drop_json(unit, &stored, name);
        alias::run_json(inputs, &job, || json_body, sink)
    } else {
        alias::run(inputs, &job, sink)
    }
}

fn alias_show(inputs: &crate::inputs::Inputs, rest: &[Vec<u8>], sink: &mut Output) -> i32 {
    let Some(unit) = rest.first() else {
        line(b"finding show: error: missing unit argument", sink);
        return 1;
    };
    if unit.first() == Some(&b'-') {
        return unknown(b"finding show", &alias::flag_name(unit), sink);
    }
    if wire::unit_ok(b"finding show", unit, sink) != 0 {
        return 1;
    }
    let Some(name) = rest.get(1) else {
        line(b"finding show: error: missing finding name", sink);
        return 1;
    };
    if name.first() == Some(&b'-') {
        return unknown(b"finding show", &alias::flag_name(name), sink);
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
            Ok(flags::Item::Short(s)) => return unknown(b"finding show", s, sink),
            Ok(flags::Item::Word(w)) => return unknown(b"finding show", w, sink),
            Ok(flags::Item::Flag { raw, .. }) => return unknown(b"finding show", raw, sink),
            Err(raw) => return unknown(b"finding show", raw, sink),
        }
    }
    let address = cat(&[b"unit#", unit, b"/finding/", name]);
    let f = if json {
        vec![alias::word_flag(b"json")]
    } else {
        Vec::new()
    };
    let job = Job::RecordGet(alias::job(inputs, vec![address], f, json));
    alias::run(inputs, &job, sink)
}

fn alias_list(inputs: &crate::inputs::Inputs, rest: &[Vec<u8>], sink: &mut Output) -> i32 {
    let Some(unit) = rest.first() else {
        line(b"finding list: error: missing unit argument", sink);
        return 1;
    };
    if unit.first() == Some(&b'-') {
        return unknown(b"finding list", &alias::flag_name(unit), sink);
    }
    if wire::unit_ok(b"finding list", unit, sink) != 0 {
        return 1;
    }
    let mut json = false;
    let mut active_only = false;
    const FLAGS: &[flags::Flag] = &[flags::word(b"json"), flags::word(b"active-only")];
    let mut rd = flags::Reader::new(FLAGS, &rest[1..]);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => json = true,
            Ok(flags::Item::Flag {
                name: b"active-only",
                value: None,
                ..
            }) => active_only = true,
            Ok(flags::Item::Short(s)) => return unknown(b"finding list", s, sink),
            Ok(flags::Item::Word(w)) => return unknown(b"finding list", w, sink),
            Ok(flags::Item::Flag { raw, .. }) => return unknown(b"finding list", raw, sink),
            Err(raw) => return unknown(b"finding list", raw, sink),
        }
    }
    if !super::records_wire::unit_record_exists(inputs, unit) {
        let _ = alias::load_or_print(inputs, unit, json, sink);
        return 1;
    }
    let prefix = cat(&[unit, b"/finding/"]);
    let store = Store::open(&inputs.opened, &inputs.edge, b"unit");
    let keys = store.record_list(&prefix).unwrap_or_default();
    let refs: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
    let vals = store.record_get_many(&refs).unwrap_or_default();
    let mut rows: Vec<(Vec<u8>, Vec<u8>, ctx_core::store_text::Record)> = Vec::new();
    for (key, val) in keys.into_iter().zip(vals) {
        let Some(bytes) = val else { continue };
        let Ok(rec) = ctx_core::store_text::parse(&bytes) else {
            continue;
        };
        rows.push((key, bytes, rec));
    }
    rows.sort_by(|a, b| {
        let ba = a.2.value(b"_born");
        let bb = b.2.value(b"_born");
        match (ba.is_empty(), bb.is_empty()) {
            (false, false) => ba.cmp(&bb).then_with(|| a.0.cmp(&b.0)),
            (true, true) => a.0.cmp(&b.0),
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
        }
    });
    let body = if json {
        ctx_core::unit_records::reads::finding_list_json(unit, &rows, active_only)
    } else {
        ctx_core::unit_records::reads::finding_list_text(&rows, active_only)
    };
    out(&body, sink);
    0
}

/// The stored finding name resolved from the stored keys: the exact spelling when its record
/// exists, then the rule's stored form, then the storage renaming rule's spelling, else the rule.
fn resolved_finding_name(inputs: &crate::inputs::Inputs, unit: &[u8], given: &[u8]) -> Vec<u8> {
    for name in ctx_core::unit_records::finding_name_candidates(unit, given) {
        let key = cat(&[unit, b"/finding/", name.as_slice()]);
        if alias::record_exists(inputs, &key) {
            return name;
        }
    }
    ctx_core::unit_records::stored_finding_name(given).unwrap_or_else(|| given.to_vec())
}

/// The uppercase NAME a new finding takes.
fn valid_name(name: &[u8], sink: &mut Output) -> Option<i32> {
    if name.is_empty()
        || !name
            .iter()
            .all(|&c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_')
    {
        line(
            &cat(&[
                b"finding: error: finding name '",
                name,
                b"' must be uppercase alphanumeric and underscores only",
            ]),
            sink,
        );
        return Some(1);
    }
    None
}

/// The NAME a read or an update addresses: the legacy lowercase names stay addressable.
fn read_name(name: &[u8], sink: &mut Output) -> Option<i32> {
    if name.is_empty()
        || !name[0].is_ascii_alphanumeric()
        || !name
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
    {
        line(
            &cat(&[
                b"finding: error: malformed finding NAME '",
                name,
                b"' (ERR_INVALID_ARGUMENT)",
            ]),
            sink,
        );
        return Some(1);
    }
    None
}

/// The flags add, update, and supersede take, in their order.
struct Flags {
    summary: Vec<u8>,
    supersedes: Vec<u8>,
    refs: Vec<Vec<u8>>,
    json: bool,
}

fn parse_flags(
    label: &[u8],
    rest: &[Vec<u8>],
    from: usize,
    supersedes_ok: bool,
    sink: &mut Output,
) -> Result<Flags, i32> {
    let mut f = Flags {
        summary: Vec::new(),
        supersedes: Vec::new(),
        refs: Vec::new(),
        json: false,
    };
    const FLAGS: &[flags::Flag] = &[
        flags::value(b"summary"),
        flags::value(b"ref"),
        flags::value(b"supersedes"),
        flags::word(b"json"),
    ];
    let mut rd = flags::Reader::new(FLAGS, &rest[from..]);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"summary",
                value: Some(v),
                ..
            }) => f.summary = v.to_vec(),
            Ok(flags::Item::Short(b"-s")) => {
                if let Some(v) = rd.raw() {
                    f.summary = v.to_vec();
                }
            }
            Ok(flags::Item::Flag {
                name: b"ref",
                value: Some(v),
                ..
            }) => f.refs.push(v.to_vec()),
            Ok(flags::Item::Short(b"-r")) => {
                if let Some(v) = rd.raw() {
                    f.refs.push(v.to_vec());
                }
            }
            Ok(flags::Item::Flag {
                raw,
                name: b"supersedes",
                value: Some(v),
            }) => {
                if !supersedes_ok {
                    return Err(unknown(label, raw, sink));
                }
                f.supersedes = v.to_vec();
            }
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => f.json = true,
            Ok(flags::Item::Short(s)) => return Err(unknown(label, s, sink)),
            Ok(flags::Item::Word(w)) => return Err(unknown(label, w, sink)),
            Ok(flags::Item::Flag { raw, .. }) => return Err(unknown(label, raw, sink)),
            Err(raw) => return Err(unknown(label, raw, sink)),
        }
    }
    Ok(f)
}

/// check_refs: each ref one line, a full address, its target existing.
fn check_refs(
    inputs: &crate::inputs::Inputs,
    refs: &[Vec<u8>],
    unit: &[u8],
    sink: &mut Output,
) -> Option<i32> {
    for r in refs {
        if r.contains(&b'\r') {
            line(
                b"ERROR: embedded carriage return in a field value (the dialect is LF)",
                sink,
            );
            return Some(1);
        }
        if let Some(rc) = write_wire::no_nl(b"--ref", r, sink) {
            return Some(rc);
        }
        if let Some(rc) = refs_wire::ok(inputs, b"finding", r, unit, sink) {
            return Some(rc);
        }
    }
    refs_wire::exist(inputs, b"finding", refs, sink)
}

fn stage_refs(
    root: &[u8],
    p: &mut Payload,
    refs: &[Vec<u8>],
    sink: &mut Output,
) -> Result<(), i32> {
    let listed: Vec<&[u8]> = refs.iter().map(|r| r.as_slice()).collect();
    p.list(root, b"refs", &listed, sink)
}

fn add(inputs: &crate::inputs::Inputs, rest: &[Vec<u8>], sink: &mut Output) -> i32 {
    let root = &inputs.root[..];
    let Some(unit) = rest.first() else {
        line(b"finding add: error: missing unit argument", sink);
        return 1;
    };
    if wire::unit_ok(b"finding add", unit, sink) != 0 {
        return 1;
    }
    let mut i = 1;
    let mut name: Vec<u8> = Vec::new();
    if let Some(n) = rest.get(i).filter(|n| n.first() != Some(&b'-')) {
        name = n.clone();
        i += 1;
    }
    let f = match parse_flags(b"finding add", rest, i, true, sink) {
        Ok(f) => f,
        Err(rc) => return rc,
    };
    if name.is_empty() {
        line(b"finding add: error: missing finding name", sink);
        return 1;
    }
    if let Some(rc) = valid_name(&name, sink) {
        return rc;
    }
    if f.summary.is_empty() {
        line(
            b"finding add: error: missing required --summary parameter",
            sink,
        );
        return 1;
    }
    if f.summary.contains(&b'\r') || f.supersedes.contains(&b'\r') {
        line(
            b"ERROR: embedded carriage return in a field value (the dialect is LF)",
            sink,
        );
        return 1;
    }
    if let Some(rc) = check_refs(inputs, &f.refs, unit, sink) {
        return rc;
    }
    if let Some(rc) = write_wire::no_nl(b"--supersedes", &f.supersedes, sink) {
        return rc;
    }
    let mut p = Payload::new(b"finding");
    let mut staged = p
        .kv(root, b"summary", &f.summary, sink)
        .and_then(|_| stage_refs(root, &mut p, &f.refs, sink));
    if !f.supersedes.is_empty() && staged.is_ok() {
        staged = p.kv(root, b"supersedes", &f.supersedes, sink);
    }
    if let Err(rc) = staged {
        return rc;
    }
    let job = Job::FindingAdd(FindingAdd {
        caller: Caller::default(),
        unit: unit.clone(),
        name: name.clone(),
        summary: Some(f.summary),
        supersedes: (!f.supersedes.is_empty()).then_some(f.supersedes),
        supersedes_reason: None,
        refs: (!f.refs.is_empty()).then_some(Refs::Handed(f.refs)),
    });
    write_job(
        inputs,
        &job,
        f.json,
        &cat(&[b"finding added: ", &name, b"\n"]),
        sink,
    )
}

fn show(inputs: &crate::inputs::Inputs, rest: &[Vec<u8>], sink: &mut Output) -> i32 {
    let root = &inputs.root[..];
    let Some(unit) = rest.first() else {
        line(b"finding show: error: missing unit argument", sink);
        return 1;
    };
    if wire::unit_ok(b"finding show", unit, sink) != 0 {
        return 1;
    }
    let Some(name) = rest.get(1) else {
        line(b"finding show: error: missing finding name", sink);
        return 1;
    };
    if let Some(rc) = read_name(name, sink) {
        return rc;
    }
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
            Ok(flags::Item::Short(s)) => return unknown(b"finding show", s, sink),
            Ok(flags::Item::Word(w)) => return unknown(b"finding show", w, sink),
            Ok(flags::Item::Flag { raw, .. }) => return unknown(b"finding show", raw, sink),
            Err(raw) => return unknown(b"finding show", raw, sink),
        }
    }
    if let Some(rc) = write_wire::scratch(root, sink) {
        return rc;
    }
    let job = Job::FindingShow(FindingShow {
        caller: Caller::default(),
        unit: unit.clone(),
        name: name.clone(),
    });
    carry(inputs, &job, json, b"finding_show", sink)
}

fn update(inputs: &crate::inputs::Inputs, rest: &[Vec<u8>], sink: &mut Output) -> i32 {
    let root = &inputs.root[..];
    let Some(unit) = rest.first() else {
        line(b"finding update: error: missing unit argument", sink);
        return 1;
    };
    if wire::unit_ok(b"finding update", unit, sink) != 0 {
        return 1;
    }
    let Some(name) = rest.get(1) else {
        line(b"finding update: error: missing finding name", sink);
        return 1;
    };
    if let Some(rc) = read_name(name, sink) {
        return rc;
    }
    let f = match parse_flags(b"finding update", rest, 2, false, sink) {
        Ok(f) => f,
        Err(rc) => return rc,
    };
    if f.summary.contains(&b'\r') {
        line(
            b"ERROR: embedded carriage return in a field value (the dialect is LF)",
            sink,
        );
        return 1;
    }
    if let Some(rc) = check_refs(inputs, &f.refs, unit, sink) {
        return rc;
    }
    if f.summary.is_empty() && f.refs.is_empty() {
        line(b"finding update: error: no field to update (give --summary or --ref) (ERR_INVALID_ARGUMENT)", sink);
        return 1;
    }
    let mut p = Payload::new(b"finding");
    let mut staged = if f.summary.is_empty() {
        Ok(())
    } else {
        p.kv(root, b"summary", &f.summary, sink)
    };
    if !f.refs.is_empty() && staged.is_ok() {
        staged = stage_refs(root, &mut p, &f.refs, sink);
    }
    if let Err(rc) = staged {
        return rc;
    }
    let job = Job::FindingUpdate(FindingUpdate {
        caller: Caller::default(),
        unit: unit.clone(),
        name: name.clone(),
        summary: (!f.summary.is_empty()).then_some(f.summary),
        refs: (!f.refs.is_empty()).then_some(Refs::Handed(f.refs)),
    });
    write_job(
        inputs,
        &job,
        f.json,
        &cat(&[b"finding updated: ", name, b"\n"]),
        sink,
    )
}

fn supersede(inputs: &crate::inputs::Inputs, rest: &[Vec<u8>], sink: &mut Output) -> i32 {
    let root = &inputs.root[..];
    let Some(unit) = rest.first() else {
        line(b"finding supersede: error: missing unit argument", sink);
        return 1;
    };
    if wire::unit_ok(b"finding supersede", unit, sink) != 0 {
        return 1;
    }
    let Some(old_name) = rest.get(1) else {
        line(b"finding supersede: error: missing old finding name", sink);
        return 1;
    };
    let Some(new_name) = rest.get(2) else {
        line(b"finding supersede: error: missing new finding name", sink);
        return 1;
    };
    let f = match parse_flags(b"finding supersede", rest, 3, false, sink) {
        Ok(f) => f,
        Err(rc) => return rc,
    };
    if let Some(rc) = read_name(old_name, sink) {
        return rc;
    }
    if let Some(rc) = valid_name(new_name, sink) {
        return rc;
    }
    if f.summary.is_empty() {
        line(
            b"finding supersede: error: missing required --summary parameter",
            sink,
        );
        return 1;
    }
    if f.summary.contains(&b'\r') {
        line(
            b"ERROR: embedded carriage return in a field value (the dialect is LF)",
            sink,
        );
        return 1;
    }
    if let Some(rc) = check_refs(inputs, &f.refs, unit, sink) {
        return rc;
    }
    let mut p = Payload::new(b"finding");
    if let Err(rc) = p
        .kv(root, b"summary", &f.summary, sink)
        .and_then(|_| stage_refs(root, &mut p, &f.refs, sink))
    {
        return rc;
    }
    let job = Job::FindingSupersede(FindingSupersede {
        caller: Caller::default(),
        unit: unit.clone(),
        old: old_name.clone(),
        new: new_name.clone(),
        summary: Some(f.summary),
        reason: None,
        refs: (!f.refs.is_empty()).then_some(Refs::Handed(f.refs)),
    });
    write_job(
        inputs,
        &job,
        f.json,
        &cat(&[b"finding superseded: ", old_name, b" by ", new_name, b"\n"]),
        sink,
    )
}

fn drop(inputs: &crate::inputs::Inputs, rest: &[Vec<u8>], sink: &mut Output) -> i32 {
    let root = &inputs.root[..];
    let Some(unit) = rest.first() else {
        line(b"finding drop: error: missing unit argument", sink);
        return 1;
    };
    if wire::unit_ok(b"finding drop", unit, sink) != 0 {
        return 1;
    }
    let Some(name) = rest.get(1) else {
        line(b"finding drop: error: missing finding name", sink);
        return 1;
    };
    if let Some(rc) = read_name(name, sink) {
        return rc;
    }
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
            Ok(flags::Item::Short(s)) => return unknown(b"finding drop", s, sink),
            Ok(flags::Item::Word(w)) => return unknown(b"finding drop", w, sink),
            Ok(flags::Item::Flag { raw, .. }) => return unknown(b"finding drop", raw, sink),
            Err(raw) => return unknown(b"finding drop", raw, sink),
        }
    }
    if let Some(rc) = write_wire::scratch(root, sink) {
        return rc;
    }
    let job = Job::FindingDrop(FindingDrop {
        caller: Caller::default(),
        unit: unit.clone(),
        name: name.clone(),
    });
    write_job(
        inputs,
        &job,
        json,
        &cat(&[b"finding dropped: ", name, b"\n"]),
        sink,
    )
}

fn list(inputs: &crate::inputs::Inputs, rest: &[Vec<u8>], sink: &mut Output) -> i32 {
    let root = &inputs.root[..];
    let Some(unit) = rest.first() else {
        line(b"finding list: error: missing unit argument", sink);
        return 1;
    };
    if wire::unit_ok(b"finding list", unit, sink) != 0 {
        return 1;
    }
    let mut which: &[u8] = b"all";
    let mut json = false;
    for a in &rest[1..] {
        match a.as_slice() {
            b"--active-only" => which = b"active",
            b"--json" => json = true,
            _ => return unknown(b"finding list", a, sink),
        }
    }
    if let Some(rc) = write_wire::scratch(root, sink) {
        return rc;
    }
    let job = Job::FindingList(FindingList {
        caller: Caller::default(),
        unit: unit.clone(),
        which: which.to_vec(),
    });
    carry(inputs, &job, json, b"finding_list", sink)
}

/// The two reads' answer from the core and the loop, for a caller that renders it itself (the
/// unit get verb's finding address): the answer's wire bytes with today's newline, or the
/// refusal the app prints.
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
    let store = Store::open(&inputs.opened, &inputs.edge, b"unit");
    let bin = inputs.ctx_bin.clone();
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
        // the two reads ask for nothing this build refuses to carry out, and a landed plan
        // always brings its answer; a run that answers otherwise is a contract breach
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => Ran {
            rc: 2,
            out: Vec::new(),
            err: b"finding: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)\n"
                .to_vec(),
            answered: false,
        },
    }
}

/// One write's run through the loop and today's text: the verb line (or the answer's JSON under
/// `--json`), then the storage's warning; a refusal through the one renderer and its exit class.
fn write_job(
    inputs: &crate::inputs::Inputs,
    job: &Job,
    json: bool,
    ok_line: &[u8],
    sink: &mut Output,
) -> i32 {
    let store = Store::open(&inputs.opened, &inputs.edge, b"unit");
    let bin = inputs.ctx_bin.clone();
    match Loop::new(store, inputs.who, bin, ctx_storage::LOCK_WAIT).run(job) {
        Outcome::Answered {
            answer, landing, ..
        } => {
            if json {
                out(&answer.wire(), sink);
                out(b"\n", sink);
            } else {
                out(ok_line, sink);
            }
            sink.err(&notice(landing.notice));
            0
        }
        Outcome::Refused(r) => {
            sink.err(&refusal::line(&r, Form::Line));
            refusal::exit_class(&r)
        }
        Outcome::LandingRefused { refusal, .. } => {
            sink.err(&refusal::line(&refusal, Form::Line));
            refusal::exit_class(&refusal)
        }
        Outcome::TurnFailed(f) => {
            let msg = f.stderr.strip_prefix(b"unit: error: ").unwrap_or(&f.stderr);
            sink.err(&cat(&[job.function().name(), b": error: ", msg]));
            f.rc
        }
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => {
            line(
                &cat(&[
                    job.function().name(),
                    b": error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)",
                ]),
                sink);
            2
        }
    }
}

/// The record's notice after the answer, one kind today.
fn notice(n: Option<Notice>) -> Vec<u8> {
    match n {
        Some(Notice::DeprecatedRoot) => wire::DEPRECATED_WARNING.to_vec(),
        None => Vec::new(),
    }
}
