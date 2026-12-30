//! The store's record verbs: get, list, put, set, and delete over the typed records a
//! container's declaration admits.

use std::io::Read;

use ctx_core::contract::{Answer as CoreAnswer, Refusal as CoreRefusal};
use ctx_core::job::{
    Caller, Job, StoreChange, StoreDeclare, StoreDelete, StoreGet, StoreList, StorePut, StoreSet,
};
use ctx_record::store::Store;
use ctx_storage::fields::Action;
use ctx_storage::flags;
use ctx_storage::records::{self, Record};

use super::wire::{self, Loaded};
use crate::stream::Output;

fn label(verb: &str) -> Vec<u8> {
    wire::cat(&[b"store ", verb.as_bytes()])
}

fn split_path(label: &[u8], path: &[u8], sink: &mut Output) -> Result<(Vec<u8>, Vec<u8>), i32> {
    let malformed = |sink: &mut Output| {
        Err(wire::fail(
            label,
            1,
            b"ERR_INVALID_ARGUMENT",
            &wire::cat(&[
                b"malformed path '",
                &wire::escape(path),
                b"' (a path is <container>/<id>)",
            ]),
            sink,
        ))
    };
    if path.iter().filter(|&&c| c == b'/').count() > 1
        || path.starts_with(b"/")
        || path.ends_with(b"/")
    {
        return malformed(sink);
    }
    let (pc, pi) = match path.iter().position(|&c| c == b'/') {
        Some(p) => (path[..p].to_vec(), path[p + 1..].to_vec()),
        None => (path.to_vec(), Vec::new()),
    };
    if !wire::word_ok(&pc) {
        return Err(wire::fail(
            label,
            1,
            b"ERR_INVALID_ARGUMENT",
            &wire::cat(&[
                b"malformed container name '",
                &wire::escape(&pc),
                b"' (letters, digits, underscore, and dash, starting with a letter or digit)",
            ]),
            sink,
        ));
    }
    if pc == wire::CONTAINERS {
        id_shape(label, &pi, sink)?;
    }
    Ok((pc, pi))
}

fn id_shape(label: &[u8], id: &[u8], sink: &mut Output) -> Result<(), i32> {
    if id.is_empty() || wire::word_ok(id) {
        return Ok(());
    }
    Err(wire::fail(
        label,
        1,
        b"ERR_INVALID_ARGUMENT",
        &wire::cat(&[
            b"malformed id '",
            &wire::escape(id),
            b"' (letters, digits, underscore, and dash, starting with a letter or digit)",
        ]),
        sink,
    ))
}

fn print_record(container: &[u8], id: &[u8], rec: &[u8], json: bool, l: &Loaded) -> Vec<u8> {
    if !json {
        return rec.to_vec();
    }
    let parsed = records::parse(rec).unwrap_or_default();
    let lists = if container == wire::CONTAINERS {
        if l.migrated.is_some() {
            vec![b"fields".to_vec(), b"moves".to_vec()]
        } else {
            vec![b"fields".to_vec(), b"retired".to_vec()]
        }
    } else {
        wire::list_names(l)
    };
    let mut out = wire::cat(&[
        b"{\"container\":",
        &records::jesc(container),
        b",\"id\":",
        &records::jesc(id),
        b",\"address\":",
        &records::jesc(&wire::cat(&[b"store#", container, b"/", id])),
        b",\"record\":",
    ]);
    out.extend_from_slice(&parsed.json(&lists));
    out.extend_from_slice(b"}\n");
    out
}

pub fn get(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let lbl = label("get");
    let mut json = false;
    let mut gp: Option<&[u8]> = None;
    const FLAGS: &[flags::Flag] = &[flags::word(b"json")];
    let mut rd = flags::Reader::new(FLAGS, args);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => json = true,
            Ok(flags::Item::Word(w)) => {
                if gp.is_some() {
                    return wire::fail(
                        &lbl,
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        b"get takes one path (usage: ctx store get <container>/<id> [--json])",
                        sink,
                    );
                }
                gp = Some(w);
            }
            Ok(flags::Item::Short(s)) => {
                return wire::fail(
                    &lbl,
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &wire::cat(&[
                        b"unknown flag '",
                        &wire::escape(s),
                        b"' (usage: ctx store get <container>/<id> [--json])",
                    ]),
                    sink,
                );
            }
            Ok(flags::Item::Flag { raw, .. }) | Err(raw) => {
                return wire::fail(
                    &lbl,
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &wire::cat(&[
                        b"unknown flag '",
                        &wire::escape(raw),
                        b"' (usage: ctx store get <container>/<id> [--json])",
                    ]),
                    sink,
                );
            }
        }
    }
    let Some(gp) = gp else {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"usage: ctx store get <container>/<id> [--json]",
            sink,
        );
    };
    let (pc, pi) = match split_path(&lbl, gp, sink) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    if pi.is_empty() {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            &wire::cat(&[
                b"get reads one entity: <container>/<id> (list ",
                &pc,
                b" lists the container)",
            ]),
            sink,
        );
    }
    let store = Store::open(&inputs.opened, &inputs.edge, wire::NS);
    if pc == wire::CONTAINERS {
        let l = match wire::decl_load(&store, &pi, &lbl, sink) {
            Ok(v) => v,
            Err(rc) => return rc,
        };
        let declaration = l.declaration_bytes();
        let job = Job::StoreGet(StoreGet {
            caller: Caller::default(),
            container: pc.clone(),
            id: pi.clone(),
            declaration,
        });
        let rec = match run_get(inputs, &job) {
            Ok(v) => v,
            Err(GetStop::Refused(r)) => return crate::unit_verbs::wire::refused(r.as_ref(), sink),
            Err(GetStop::Failed { rc, err }) => {
                sink.err(&err);
                return rc;
            }
        };
        wire::out(&print_record(&pc, &pi, &rec, json, &l), sink);
        return 0;
    }
    let l = match wire::decl_load(&store, &pc, &lbl, sink) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let declaration = l.declaration_bytes();
    let job = Job::StoreGet(StoreGet {
        caller: Caller::default(),
        container: pc.clone(),
        id: pi.clone(),
        declaration,
    });
    let rec = match run_get(inputs, &job) {
        Ok(v) => v,
        Err(GetStop::Refused(r)) => {
            match removed_get(&store, &lbl, &l, &pc, &pi, json, sink) {
                Ok(Some(out)) => {
                    wire::out(&out, sink);
                    return 0;
                }
                Ok(None) => {}
                Err(rc) => return rc,
            }
            return crate::unit_verbs::wire::refused(r.as_ref(), sink);
        }
        Err(GetStop::Failed { rc, err }) => {
            sink.err(&err);
            return rc;
        }
    };
    let eff = match wire::effective(&l, &rec, &lbl, sink) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    wire::out(&print_record(&pc, &pi, &eff, json, &l), sink);
    0
}

/// The removed answer of a missing or retired store record over its standing removal record, or a
/// legacy declaration's retired list when no removal record stands. `None` keeps the core's
/// refusal for a missing id the record does not name.
fn removed_get(
    store: &Store,
    lbl: &[u8],
    l: &Loaded,
    container: &[u8],
    id: &[u8],
    json: bool,
    sink: &mut Output,
) -> Result<Option<Vec<u8>>, i32> {
    let record_name = wire::cat(&[container, b"/", id]);
    let rkey = ctx_core::record_write::trace::removal_key(&record_name);
    let removal = wire::fetch_record(store, &rkey, lbl, sink)?;
    let decl = l.declaration_bytes();
    let Some(answer) =
        ctx_core::store_decl::removed_store_answer(decl.as_deref(), removal.as_deref(), id)
    else {
        return Ok(None);
    };
    let address = wire::cat(&[b"store#", &record_name]);
    let out = if json {
        let mut o = ctx_core::wire::reads_text::get_removed_json(
            &address,
            container,
            id,
            &answer.why,
            &answer.at,
        );
        o.push(b'\n');
        o
    } else {
        ctx_core::wire::reads_text::get_removed_text(&address, &answer.why, &answer.at)
    };
    Ok(Some(out))
}

/// Why one store get job did not answer a record: the core's refusal, or the loop's own failure.
enum GetStop {
    Refused(Box<CoreRefusal>),
    Failed { rc: i32, err: Vec<u8> },
}

/// One store get job through the core and the loop: the record it answers, or the refusal or
/// failure its caller renders.
fn run_get(inputs: &crate::inputs::Inputs, job: &Job) -> Result<Vec<u8>, GetStop> {
    let answer = match wire::job(inputs, job) {
        wire::Ran::Answered { answer, .. } => *answer,
        wire::Ran::Refused(r) => return Err(GetStop::Refused(Box::new(r))),
        wire::Ran::Failed { rc, err } => return Err(GetStop::Failed { rc, err }),
    };
    match answer {
        CoreAnswer::StoreGot { record, .. } => Ok(record),
        _ => Err(GetStop::Failed {
            rc: 2,
            err: Vec::new(),
        }),
    }
}

pub fn list(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let lbl = label("list");
    let mut json = false;
    let mut dropped = false;
    let mut container: Option<&[u8]> = None;
    let mut filters: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for a in args {
        match flags::classify(a) {
            flags::Kind::Flag {
                name: b"json",
                value: None,
            } => json = true,
            flags::Kind::Flag {
                name: b"dropped",
                value: None,
            } => dropped = true,
            flags::Kind::Flag {
                name,
                value: Some(v),
            } => filters.push((name.to_vec(), v.to_vec())),
            flags::Kind::Word(w) => {
                if container.is_some() {
                    return wire::fail(&lbl, 1, b"ERR_INVALID_ARGUMENT", b"list takes one container (usage: ctx store list <container> [--<field>=<value>]... [--json])", sink);
                }
                container = Some(w);
            }
            flags::Kind::Short(_) | flags::Kind::Flag { .. } => {
                return wire::fail(
                    &lbl,
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &wire::cat(&[
                        b"unknown flag '",
                        &wire::escape(a),
                        b"' (a filter is --<field>=<value>)",
                    ]),
                    sink,
                );
            }
        }
    }
    let Some(lc) = container else {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"usage: ctx store list <container> [--<field>=<value>]... [--json]",
            sink,
        );
    };
    if lc.contains(&b'/') {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            &wire::cat(&[
                b"list takes a container, not a path ('",
                &wire::escape(lc),
                b"')",
            ]),
            sink,
        );
    }
    let (pc, _) = match split_path(&lbl, lc, sink) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let store = Store::open(&inputs.opened, &inputs.edge, wire::NS);
    if pc != wire::CONTAINERS {
        if dropped {
            return wire::fail(
                &lbl,
                1,
                b"ERR_INVALID_ARGUMENT",
                b"--dropped lists the dropped containers: list containers --dropped",
                sink,
            );
        }
        let l = match wire::decl_load(&store, &pc, &lbl, sink) {
            Ok(v) => v,
            Err(rc) => return rc,
        };
        let declaration = l.declaration_bytes();
        let job = Job::StoreList(StoreList {
            caller: Caller::default(),
            container: pc.clone(),
            declaration,
            filters: filters.clone(),
        });
        let (keys, values) = match run_list(inputs, &job, sink) {
            Ok(CoreAnswer::StoreListed { keys, values, .. }) => (keys, values),
            Ok(_) => return 2,
            Err(rc) => return rc,
        };
        let mut shown = 0usize;
        let mut body = Vec::new();
        let mut strays: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        if json {
            body.extend_from_slice(&wire::cat(&[
                b"{\"container\":",
                &records::jesc(&pc),
                b",\"records\":[",
            ]));
        }
        let prefix = wire::cat(&[&pc, b"/"]);
        for (i, k) in keys.iter().enumerate() {
            let id = k.as_slice().strip_prefix(prefix.as_slice()).unwrap_or(k);
            let raw = values.get(i).cloned().flatten().unwrap_or_default();
            let mut stray_reason: Option<Vec<u8>> = None;
            if let Err(e) = ctx_core::store_text::parse(&raw) {
                stray_reason = Some(ctx_record::refusal::store_text_body(&e.kind, e.line));
            } else if !wire::word_ok(id) {
                stray_reason = Some(wire::cat(&[
                    b"malformed id '",
                    &wire::escape(id),
                    b"' (letters, digits, underscore, and dash, starting with a letter or digit)",
                ]));
            }
            let eff = if stray_reason.is_some() {
                Vec::new()
            } else {
                match wire::effective_result(&l, &raw) {
                    Ok(v) => v,
                    Err(e) => {
                        stray_reason = Some(ctx_record::refusal::store_text_body(&e.kind, e.line));
                        Vec::new()
                    }
                }
            };
            if let Some(reason) = stray_reason {
                strays.push((k.clone(), wire::cat(&[b"not a record: ", &reason])));
                continue;
            }
            let parsed = records::parse(&eff).unwrap_or_default();
            if !parsed.matches(&filters) {
                continue;
            }
            if json {
                if shown > 0 {
                    body.push(b',');
                }
                body.extend_from_slice(&wire::cat(&[
                    b"{\"id\":",
                    &records::jesc(id),
                    b",\"address\":",
                    &records::jesc(&wire::cat(&[b"store#", &pc, b"/", id])),
                    b",\"record\":",
                ]));
                body.extend_from_slice(&parsed.json(&wire::list_names(&l)));
                body.push(b'}');
            } else {
                body.extend_from_slice(&parsed.text(id));
            }
            shown += 1;
        }
        if json {
            body.extend_from_slice(&wire::cat(&[b"],\"total\":", shown.to_string().as_bytes()]));
            if !strays.is_empty() {
                body.extend_from_slice(b",\"strays\":[");
                for (i, (key, reason)) in strays.iter().enumerate() {
                    if i > 0 {
                        body.push(b',');
                    }
                    body.extend_from_slice(&wire::cat(&[
                        b"{\"key\":",
                        &records::jesc(key),
                        b",\"reason\":",
                        &records::jesc(reason),
                        b"}",
                    ]));
                }
                body.push(b']');
            }
            body.extend_from_slice(b"}\n");
        } else {
            for (key, reason) in &strays {
                body.extend_from_slice(&wire::cat(&[key, b": ", reason, b"\n"]));
            }
        }
        wire::out(&body, sink);
        return 0;
    }
    if !filters.is_empty() {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"list containers takes no field filter",
            sink,
        );
    }
    let job = Job::StoreList(StoreList {
        caller: Caller::default(),
        container: pc.clone(),
        declaration: None,
        filters: Vec::new(),
    });
    let (keys, values) = match run_list(inputs, &job, sink) {
        Ok(CoreAnswer::StoreContainers { keys, values }) => (keys, values),
        Ok(_) => return 2,
        Err(rc) => return rc,
    };
    let mut entries: Vec<(Vec<u8>, Vec<u8>, bool)> = Vec::new();
    for (i, k) in keys.iter().enumerate() {
        let raw = values.get(i).cloned().flatten().unwrap_or_default();
        let name = k.strip_prefix(b"containers/").unwrap_or(k).to_vec();
        if entries.iter().any(|(n, _, _)| n == &name) {
            continue;
        }
        entries.push((name, raw, false));
    }
    let migrated = match wire::migrated_declarations(&store, &lbl, sink) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    for (name, raw) in migrated {
        if entries.iter().any(|(n, _, _)| n == &name) {
            continue;
        }
        entries.push((name, raw, true));
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let mut shown = 0usize;
    let mut body = Vec::new();
    if json {
        body.extend_from_slice(b"{\"container\":\"containers\",\"records\":[");
    }
    for (name, raw, migrated) in &entries {
        let parsed = records::parse(raw).unwrap_or_default();
        let is_dropped = parsed.value(b"state") == b"dropped";
        if is_dropped != dropped {
            continue;
        }
        if json {
            if shown > 0 {
                body.push(b',');
            }
            body.extend_from_slice(&wire::cat(&[
                b"{\"id\":",
                &records::jesc(name),
                b",\"address\":",
                &records::jesc(&wire::cat(&[b"store#containers/", name])),
                b",\"record\":",
            ]));
            let lists = if *migrated {
                vec![b"fields".to_vec(), b"moves".to_vec()]
            } else {
                vec![b"fields".to_vec(), b"retired".to_vec()]
            };
            body.extend_from_slice(&parsed.json(&lists));
            body.push(b'}');
        } else {
            let keep: Vec<records::Field> = parsed
                .fields
                .iter()
                .filter(|f| matches!(f.name.as_slice(), b"description" | b"minting"))
                .cloned()
                .collect();
            body.extend_from_slice(&Record { fields: keep }.text(name));
        }
        shown += 1;
    }
    if json {
        body.extend_from_slice(&wire::cat(&[
            b"],\"total\":",
            shown.to_string().as_bytes(),
            b"}\n",
        ]));
    }
    wire::out(&body, sink);
    0
}

/// One store list job through the core and the loop: the answer it carries, or the refusal's exit
/// code after the one renderer's line.
fn run_list(
    inputs: &crate::inputs::Inputs,
    job: &Job,
    sink: &mut Output,
) -> Result<CoreAnswer, i32> {
    match wire::job(inputs, job) {
        wire::Ran::Answered { answer, .. } => Ok(*answer),
        wire::Ran::Refused(r) => Err(crate::unit_verbs::wire::refused(&r, sink)),
        wire::Ran::Failed { rc, err } => {
            sink.err(&err);
            Err(rc)
        }
    }
}

fn parse_writes(lbl: &[u8], args: &[Vec<u8>], sink: &mut Output) -> Result<Vec<Action>, i32> {
    let mut actions = Vec::new();
    let mut stdin_field: Vec<u8> = Vec::new();
    for a in args {
        let (op, f, v): (&[u8], &[u8], &[u8]) = match flags::classify(a) {
            flags::Kind::Flag {
                name: b"unset",
                value: Some(v),
            } => (b"unset", v, b""),
            flags::Kind::Flag {
                name: b"stdin",
                value: Some(v),
            } => (b"stdin", v, b""),
            flags::Kind::Flag { name, value } if name.starts_with(b"add-") => {
                (b"add", &name[4..], value.unwrap_or_default())
            }
            flags::Kind::Flag { name, value } if name.starts_with(b"remove-") => {
                (b"remove", &name[7..], value.unwrap_or_default())
            }
            flags::Kind::Flag {
                name,
                value: Some(v),
            } => (b"set", name, v),
            _ => {
                return Err(wire::fail(
                    lbl,
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &wire::cat(&[
                        b"unknown argument '",
                        &wire::escape(a),
                        b"' (a write takes --<field>=<value>, --add-<field>=<item>, --remove-<field>=<item>, --unset=<field>, or --stdin=<field>)",
                    ]), sink));
            }
        };
        if f.is_empty() {
            return Err(wire::fail(
                lbl,
                1,
                b"ERR_INVALID_ARGUMENT",
                &wire::cat(&[b"argument '", &wire::escape(a), b"' names no field"]),
                sink,
            ));
        }
        if f.contains(&b'\n') || f.contains(&b'\t') || f.contains(&b'\r') {
            return Err(wire::fail(
                lbl,
                1,
                b"ERR_INVALID_ARGUMENT",
                &wire::cat(&[
                    b"argument '",
                    &wire::escape(a),
                    b"' names a malformed field",
                ]),
                sink,
            ));
        }
        match op {
            b"unset" => actions.push(Action::Unset(f.to_vec())),
            b"stdin" => {
                if !stdin_field.is_empty() {
                    return Err(wire::fail(
                        lbl,
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        &wire::cat(&[
                            b"one block per call: --stdin names '",
                            &stdin_field,
                            b"' already",
                        ]),
                        sink,
                    ));
                }
                stdin_field = f.to_vec();
                let mut body = Vec::new();
                if std::io::stdin().read_to_end(&mut body).is_err() {
                    return Err(wire::fail(
                        lbl,
                        2,
                        b"ERR_STORAGE_READ",
                        b"cannot read the block on stdin",
                        sink,
                    ));
                }
                if body.last() == Some(&b'\n') {
                    body.pop();
                }
                actions.push(Action::Block(f.to_vec(), body));
            }
            b"add" => actions.push(Action::Add(f.to_vec(), v.to_vec())),
            b"remove" => actions.push(Action::Remove(f.to_vec(), v.to_vec())),
            _ => actions.push(Action::Set(f.to_vec(), v.to_vec())),
        }
    }
    Ok(actions)
}

pub fn put(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let lbl = label("put");
    let Some(pp) = args.first() else {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"usage: ctx store put <container>/<id> | <container> [--<field>=<value>]... [--add-<field>=<item>]... [--unset=<field>]... [--stdin=<field>]", sink);
    };
    if pp.first() == Some(&b'-') {
        return wire::fail(&lbl, 1, b"ERR_INVALID_ARGUMENT", b"put takes the path first (usage: ctx store put <container>/<id> | <container> [flags])", sink);
    }
    let actions = match parse_writes(&lbl, &args[1..], sink) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let (pc, pi) = match split_path(&lbl, pp, sink) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    if pc == wire::CONTAINERS {
        if pi.is_empty() {
            return wire::fail(
                &lbl,
                1,
                b"ERR_INVALID_ARGUMENT",
                b"put containers/<name> declares a container",
                sink,
            );
        }
        if pi == wire::CONTAINERS {
            return wire::fail(
                &lbl,
                1,
                b"ERR_INVALID_ARGUMENT",
                b"'containers' is the store's reserved container name",
                sink,
            );
        }
        let store = Store::open(&inputs.opened, &inputs.edge, wire::NS);
        let migrated = match wire::decl_load(&store, &pi, &lbl, sink) {
            Ok(l) => match &l.migrated {
                Some(raw) => Some(raw.clone()),
                None if l.state == wire::State::Absent && wire::format_two_drawer(inputs) => {
                    Some(Vec::new())
                }
                None => None,
            },
            Err(rc) => return rc,
        };
        let job = Job::StoreDeclare(StoreDeclare {
            caller: Caller::default(),
            namespace: wire::NS.to_vec(),
            container: pi,
            actions,
            date: inputs.date.clone(),
            now: inputs.now.clone(),
            migrated,
        });
        return run_wrote(inputs, &job, sink);
    }
    let store = Store::open(&inputs.opened, &inputs.edge, wire::NS);
    let migrated = match wire::decl_load(&store, &pc, &lbl, sink) {
        Ok(l) => l.migrated,
        Err(rc) => return rc,
    };
    let job = Job::StorePut(StorePut {
        caller: Caller::default(),
        namespace: wire::NS.to_vec(),
        container: pc,
        id: pi,
        actions,
        now: inputs.now.clone(),
        date: inputs.date.clone(),
        seed: inputs.seed,
        who: inputs.who,
        counter: wire::next_counter(),
        migrated,
    });
    run_wrote(inputs, &job, sink)
}

pub fn set(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let lbl = label("set");
    let Some(sp) = args.first() else {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"usage: ctx store set <container>/<id> [--<field>=<value>]... [--add-<field>=<item>]... [--remove-<field>=<item>]... [--unset=<field>]... [--stdin=<field>]", sink);
    };
    if sp.first() == Some(&b'-') {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"set takes the path first (usage: ctx store set <container>/<id> [flags])",
            sink,
        );
    }
    let actions = match parse_writes(&lbl, &args[1..], sink) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    if actions.is_empty() {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"set takes at least one field flag",
            sink,
        );
    }
    let (pc, pi) = match split_path(&lbl, sp, sink) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    if pi.is_empty() {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"set changes one entity: <container>/<id>",
            sink,
        );
    }
    if pc == wire::CONTAINERS {
        let store = Store::open(&inputs.opened, &inputs.edge, wire::NS);
        let migrated = match wire::decl_load(&store, &pi, &lbl, sink) {
            Ok(l) => l.migrated,
            Err(rc) => return rc,
        };
        let job = Job::StoreChange(StoreChange {
            caller: Caller::default(),
            namespace: wire::NS.to_vec(),
            container: pi,
            actions,
            date: inputs.date.clone(),
            now: inputs.now.clone(),
            migrated,
        });
        return run_wrote(inputs, &job, sink);
    }
    let store = Store::open(&inputs.opened, &inputs.edge, wire::NS);
    let migrated = match wire::decl_load(&store, &pc, &lbl, sink) {
        Ok(l) => l.migrated,
        Err(rc) => return rc,
    };
    let job = Job::StoreSet(StoreSet {
        caller: Caller::default(),
        namespace: wire::NS.to_vec(),
        container: pc,
        id: pi,
        actions,
        now: inputs.now.clone(),
        date: inputs.date.clone(),
        migrated,
    });
    run_wrote(inputs, &job, sink)
}

/// One put or set job through the core and the loop: the id the plan wrote, printed as today, or
/// the refusal's exit code after the one renderer's line.
fn run_wrote(inputs: &crate::inputs::Inputs, job: &Job, sink: &mut Output) -> i32 {
    match wire::job(inputs, job) {
        wire::Ran::Answered { answer, .. } => match *answer {
            CoreAnswer::StoreWrote { id, .. } => {
                wire::out(&wire::cat(&[&id, b"\n"]), sink);
                0
            }
            _ => 2,
        },
        wire::Ran::Refused(r) => crate::unit_verbs::wire::refused(&r, sink),
        wire::Ran::Failed { rc, err } => {
            sink.err(&err);
            rc
        }
    }
}

pub fn delete(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let lbl = label("delete");
    const FLAGS: &[flags::Flag] = &[flags::value(b"why")];
    const USAGE: &[u8] = b"usage: ctx store delete <container>/<id> --why=\"<reason>\"";
    let mut path: Option<&[u8]> = None;
    let mut why: Option<&[u8]> = None;
    let mut rd = flags::Reader::new(FLAGS, args);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"why",
                value: Some(v),
                ..
            }) => {
                if why.is_some() {
                    return wire::fail(
                        &lbl,
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        &wire::cat(&[b"--why is given twice (", USAGE, b")"]),
                        sink,
                    );
                }
                why = Some(v);
            }
            Ok(flags::Item::Word(w)) => {
                if path.is_some() {
                    return wire::fail(
                        &lbl,
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        &wire::cat(&[b"delete takes one path (", USAGE, b")"]),
                        sink,
                    );
                }
                path = Some(w);
            }
            Ok(flags::Item::Short(_)) | Ok(flags::Item::Flag { .. }) | Err(_) => {
                return wire::fail(
                    &lbl,
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &wire::cat(&[b"unknown argument (", USAGE, b")"]),
                    sink,
                );
            }
        }
    }
    let Some(path) = path else {
        return wire::fail(&lbl, 1, b"ERR_INVALID_ARGUMENT", USAGE, sink);
    };
    let Some(why) = why.filter(|v| !v.is_empty()) else {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"a reason is required (--why=\"<reason>\")",
            sink,
        );
    };
    if why.contains(&b'\n') || why.contains(&b'\r') {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"a reason is one line (no newline)",
            sink,
        );
    }
    let (pc, pi) = match split_path(&lbl, path, sink) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    if pi.is_empty() {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"delete removes one entity: <container>/<id>",
            sink,
        );
    }
    let store = Store::open(&inputs.opened, &inputs.edge, wire::NS);
    let target: &[u8] = if pc == wire::CONTAINERS { &pi } else { &pc };
    let migrated = match wire::decl_load(&store, target, &lbl, sink) {
        Ok(l) => l.migrated,
        Err(rc) => return rc,
    };
    let job = Job::StoreDelete(StoreDelete {
        caller: Caller::default(),
        namespace: wire::NS.to_vec(),
        container: pc,
        id: pi,
        reason: why.to_vec(),
        now: inputs.now.clone(),
        migrated,
    });
    run_deleted(inputs, &job, sink)
}

/// One store delete job through the core and the loop: the id or name the plan removed, printed
/// as today, or the refusal's exit code after the one renderer's line.
fn run_deleted(inputs: &crate::inputs::Inputs, job: &Job, sink: &mut Output) -> i32 {
    match wire::job(inputs, job) {
        wire::Ran::Answered { answer, .. } => match *answer {
            CoreAnswer::StoreDeleted { id } => {
                wire::out(&wire::cat(&[&id, b"\n"]), sink);
                0
            }
            _ => 2,
        },
        wire::Ran::Refused(r) => crate::unit_verbs::wire::refused(&r, sink),
        wire::Ran::Failed { rc, err } => {
            sink.err(&err);
            rc
        }
    }
}
