//! The store's record verbs: get, list, put, set, and delete over the typed records a
//! container's declaration admits.

use std::io::{Read, Write};

use ctx_core::contract::Answer as CoreAnswer;
use ctx_core::job::{Caller, Job, StoreGet, StoreList, StorePut, StoreSet};
use ctx_record::store::Store;
use ctx_storage::fields::Action;
use ctx_storage::flags;
use ctx_storage::records::{self, Record};

use super::declaration;
use super::wire::{self, Loaded, State};

fn label(verb: &str) -> Vec<u8> {
    wire::cat(&[b"store ", verb.as_bytes()])
}

fn split_path(label: &[u8], path: &[u8]) -> Result<(Vec<u8>, Vec<u8>), i32> {
    let malformed = || {
        Err(wire::fail(
            label,
            1,
            b"ERR_INVALID_ARGUMENT",
            &wire::cat(&[
                b"malformed path '",
                &wire::escape(path),
                b"' (a path is <container>/<id>)",
            ]),
        ))
    };
    if path.iter().filter(|&&c| c == b'/').count() > 1
        || path.starts_with(b"/")
        || path.ends_with(b"/")
    {
        return malformed();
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
        ));
    }
    if pc == wire::CONTAINERS {
        id_shape(label, &pi)?;
    }
    Ok((pc, pi))
}

fn id_shape(label: &[u8], id: &[u8]) -> Result<(), i32> {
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
    ))
}

fn live_for_write(label: &[u8], store: &Store, pc: &[u8]) -> Result<Loaded, i32> {
    let l = wire::decl_load(store, pc, label)?;
    match l.state {
        State::Absent => Err(wire::fail(
            label,
            1,
            b"ERR_SCHEMA_VIOLATION",
            &wire::cat(&[
                b"container '",
                pc,
                b"' is not declared (put containers/",
                pc,
                b" declares it)",
            ]),
        )),
        State::Dropped => Err(wire::fail(
            label,
            1,
            b"ERR_SCHEMA_VIOLATION",
            &wire::cat(&[
                b"container '",
                pc,
                b"' is dropped (put containers/",
                pc,
                b" declares it again)",
            ]),
        )),
        State::Live => Ok(l),
    }
}

fn record_missing(label: &[u8], l: &Loaded, pc: &[u8], pi: &[u8]) -> i32 {
    if wire::retired_has(l, pi) {
        return wire::fail(
            label,
            1,
            b"ERR_ENTITY_NOT_FOUND",
            &wire::cat(&[
                b"record '",
                pc,
                b"/",
                pi,
                b"' is retired (a deleted id is never handed out again)",
            ]),
        );
    }
    wire::fail(
        label,
        1,
        b"ERR_ENTITY_NOT_FOUND",
        &wire::cat(&[b"record '", pc, b"/", pi, b"' not found"]),
    )
}

fn fetch_record(
    label: &[u8],
    store: &Store,
    pc: &[u8],
    pi: &[u8],
    l: &Loaded,
) -> Result<Vec<u8>, i32> {
    match wire::fetch(store, &wire::cat(&[pc, b"/", pi]), label)? {
        Some(v) => Ok(v),
        None => Err(record_missing(label, l, pc, pi)),
    }
}

fn print_record(container: &[u8], id: &[u8], rec: &[u8], json: bool, l: &Loaded) -> Vec<u8> {
    if !json {
        return rec.to_vec();
    }
    let parsed = records::parse(rec).unwrap_or_default();
    let lists = if container == wire::CONTAINERS {
        vec![b"fields".to_vec(), b"retired".to_vec()]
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

pub fn get(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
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
        );
    };
    let (pc, pi) = match split_path(&lbl, gp) {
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
        );
    }
    let store = Store::open(root, wire::NS);
    if pc == wire::CONTAINERS {
        let l = match wire::decl_load(&store, &pi, &lbl) {
            Ok(v) => v,
            Err(rc) => return rc,
        };
        let declaration = match l.state {
            State::Absent => None,
            State::Live | State::Dropped => Some(l.record.emit(&[])),
        };
        let job = Job::StoreGet(StoreGet {
            caller: Caller::default(),
            container: pc.clone(),
            id: pi.clone(),
            declaration,
        });
        let rec = match run_get(inputs, &job) {
            Ok(v) => v,
            Err(rc) => return rc,
        };
        wire::out(&print_record(&pc, &pi, &rec, json, &l));
        return 0;
    }
    let l = match wire::decl_load(&store, &pc, &lbl) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let declaration = match l.state {
        State::Absent => None,
        State::Live | State::Dropped => Some(l.record.emit(&[])),
    };
    let job = Job::StoreGet(StoreGet {
        caller: Caller::default(),
        container: pc.clone(),
        id: pi.clone(),
        declaration,
    });
    let rec = match run_get(inputs, &job) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let eff = match wire::effective(&l, &rec, &lbl) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    wire::out(&print_record(&pc, &pi, &eff, json, &l));
    0
}

/// One store get job through the core and the loop: the record it answers, or the refusal's exit
/// code after the one renderer's line.
fn run_get(inputs: &crate::inputs::Inputs, job: &Job) -> Result<Vec<u8>, i32> {
    let answer = match wire::job(inputs, job) {
        wire::Ran::Answered { answer, .. } => *answer,
        wire::Ran::Refused(r) => return Err(crate::unit_verbs::wire::refused(&r)),
        wire::Ran::Failed { rc, err } => {
            let _ = std::io::stderr().write_all(&err);
            return Err(rc);
        }
    };
    match answer {
        CoreAnswer::StoreGot { record, .. } => Ok(record),
        _ => Err(2),
    }
}

pub fn list(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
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
                    return wire::fail(&lbl, 1, b"ERR_INVALID_ARGUMENT", b"list takes one container (usage: ctx store list <container> [--<field>=<value>]... [--json])");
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
        );
    }
    let (pc, _) = match split_path(&lbl, lc) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let store = Store::open(root, wire::NS);
    if pc != wire::CONTAINERS {
        if dropped {
            return wire::fail(
                &lbl,
                1,
                b"ERR_INVALID_ARGUMENT",
                b"--dropped lists the dropped containers: list containers --dropped",
            );
        }
        let l = match wire::decl_load(&store, &pc, &lbl) {
            Ok(v) => v,
            Err(rc) => return rc,
        };
        let declaration = match l.state {
            State::Absent => None,
            State::Live | State::Dropped => Some(l.record.emit(&[])),
        };
        let job = Job::StoreList(StoreList {
            caller: Caller::default(),
            container: pc.clone(),
            declaration,
            filters: filters.clone(),
        });
        let (keys, values) = match run_list(inputs, &job) {
            Ok(CoreAnswer::StoreListed { keys, values, .. }) => (keys, values),
            Ok(_) => return 2,
            Err(rc) => return rc,
        };
        let mut shown = 0usize;
        let mut body = Vec::new();
        if json {
            body.extend_from_slice(&wire::cat(&[
                b"{\"container\":",
                &records::jesc(&pc),
                b",\"records\":[",
            ]));
        }
        for (i, k) in keys.iter().enumerate() {
            let raw = values.get(i).cloned().flatten().unwrap_or_default();
            let eff = match wire::effective(&l, &raw, &lbl) {
                Ok(v) => v,
                Err(rc) => return rc,
            };
            let parsed = records::parse(&eff).unwrap_or_default();
            if !parsed.matches(&filters) {
                continue;
            }
            let id = k
                .as_slice()
                .strip_prefix(&wire::cat(&[&pc, b"/"])[..])
                .unwrap_or(k);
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
            body.extend_from_slice(&wire::cat(&[
                b"],\"total\":",
                shown.to_string().as_bytes(),
                b"}\n",
            ]));
        }
        wire::out(&body);
        return 0;
    }
    if !filters.is_empty() {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"list containers takes no field filter",
        );
    }
    let job = Job::StoreList(StoreList {
        caller: Caller::default(),
        container: pc.clone(),
        declaration: None,
        filters: Vec::new(),
    });
    let (keys, values) = match run_list(inputs, &job) {
        Ok(CoreAnswer::StoreContainers { keys, values }) => (keys, values),
        Ok(_) => return 2,
        Err(rc) => return rc,
    };
    let mut shown = 0usize;
    let mut body = Vec::new();
    if json {
        body.extend_from_slice(b"{\"container\":\"containers\",\"records\":[");
    }
    for (i, k) in keys.iter().enumerate() {
        let raw = values.get(i).cloned().flatten().unwrap_or_default();
        let parsed = records::parse(&raw).unwrap_or_default();
        let is_dropped = parsed.value(b"state") == b"dropped";
        if is_dropped != dropped {
            continue;
        }
        let name = k.strip_prefix(b"containers/").unwrap_or(k);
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
            body.extend_from_slice(&parsed.json(&[b"fields".to_vec(), b"retired".to_vec()]));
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
    wire::out(&body);
    0
}

/// One store list job through the core and the loop: the answer it carries, or the refusal's exit
/// code after the one renderer's line.
fn run_list(inputs: &crate::inputs::Inputs, job: &Job) -> Result<CoreAnswer, i32> {
    match wire::job(inputs, job) {
        wire::Ran::Answered { answer, .. } => Ok(*answer),
        wire::Ran::Refused(r) => Err(crate::unit_verbs::wire::refused(&r)),
        wire::Ran::Failed { rc, err } => {
            let _ = std::io::stderr().write_all(&err);
            Err(rc)
        }
    }
}

fn parse_writes(lbl: &[u8], args: &[Vec<u8>]) -> Result<Vec<Action>, i32> {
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
                    ]),
                ));
            }
        };
        if f.is_empty() {
            return Err(wire::fail(
                lbl,
                1,
                b"ERR_INVALID_ARGUMENT",
                &wire::cat(&[b"argument '", &wire::escape(a), b"' names no field"]),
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

pub fn put(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let lbl = label("put");
    let Some(pp) = args.first() else {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"usage: ctx store put <container>/<id> | <container> [--<field>=<value>]... [--add-<field>=<item>]... [--unset=<field>]... [--stdin=<field>]",
        );
    };
    if pp.first() == Some(&b'-') {
        return wire::fail(&lbl, 1, b"ERR_INVALID_ARGUMENT", b"put takes the path first (usage: ctx store put <container>/<id> | <container> [flags])");
    }
    let actions = match parse_writes(&lbl, &args[1..]) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let (pc, pi) = match split_path(&lbl, pp) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let store = Store::open(root, wire::NS);
    if pc == wire::CONTAINERS {
        if pi.is_empty() {
            return wire::fail(
                &lbl,
                1,
                b"ERR_INVALID_ARGUMENT",
                b"put containers/<name> declares a container",
            );
        }
        if pi == wire::CONTAINERS {
            return wire::fail(
                &lbl,
                1,
                b"ERR_INVALID_ARGUMENT",
                b"'containers' is the store's reserved container name",
            );
        }
        let _lock = match store.lock(inputs.who) {
            Ok(l) => l,
            Err(f) => return wire::frame(&lbl, &f),
        };
        return match declaration::declare(&store, &pi, &actions, &inputs.date, &lbl) {
            Ok(id) => {
                wire::out(&wire::cat(&[&id, b"\n"]));
                0
            }
            Err(rc) => rc,
        };
    }
    let job = Job::StorePut(StorePut {
        caller: Caller::default(),
        namespace: wire::NS.to_vec(),
        container: pc,
        id: pi,
        actions,
        date: inputs.date.clone(),
        seed: inputs.seed,
        who: inputs.who,
        counter: wire::next_counter(),
    });
    run_wrote(inputs, &job)
}

pub fn set(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let lbl = label("set");
    let Some(sp) = args.first() else {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"usage: ctx store set <container>/<id> [--<field>=<value>]... [--add-<field>=<item>]... [--remove-<field>=<item>]... [--unset=<field>]... [--stdin=<field>]",
        );
    };
    if sp.first() == Some(&b'-') {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"set takes the path first (usage: ctx store set <container>/<id> [flags])",
        );
    }
    let actions = match parse_writes(&lbl, &args[1..]) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    if actions.is_empty() {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"set takes at least one field flag",
        );
    }
    let (pc, pi) = match split_path(&lbl, sp) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    if pi.is_empty() {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"set changes one entity: <container>/<id>",
        );
    }
    let store = Store::open(root, wire::NS);
    if pc == wire::CONTAINERS {
        let _lock = match store.lock(inputs.who) {
            Ok(l) => l,
            Err(f) => return wire::frame(&lbl, &f),
        };
        return match declaration::change(&store, &pi, &actions, &inputs.date, &lbl) {
            Ok(id) => {
                wire::out(&wire::cat(&[&id, b"\n"]));
                0
            }
            Err(rc) => rc,
        };
    }
    let job = Job::StoreSet(StoreSet {
        caller: Caller::default(),
        namespace: wire::NS.to_vec(),
        container: pc,
        id: pi,
        actions,
        date: inputs.date.clone(),
    });
    run_wrote(inputs, &job)
}

/// One put or set job through the core and the loop: the id the plan wrote, printed as today, or
/// the refusal's exit code after the one renderer's line.
fn run_wrote(inputs: &crate::inputs::Inputs, job: &Job) -> i32 {
    match wire::job(inputs, job) {
        wire::Ran::Answered { answer, .. } => match *answer {
            CoreAnswer::StoreWrote { id, .. } => {
                wire::out(&wire::cat(&[&id, b"\n"]));
                0
            }
            _ => 2,
        },
        wire::Ran::Refused(r) => crate::unit_verbs::wire::refused(&r),
        wire::Ran::Failed { rc, err } => {
            let _ = std::io::stderr().write_all(&err);
            rc
        }
    }
}

pub fn delete(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let lbl = label("delete");
    if args.len() != 1 || args[0].first() == Some(&b'-') {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"usage: ctx store delete <container>/<id>",
        );
    }
    let (pc, pi) = match split_path(&lbl, &args[0]) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    if pi.is_empty() {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"delete removes one entity: <container>/<id>",
        );
    }
    let store = Store::open(root, wire::NS);
    if pc == wire::CONTAINERS {
        let _lock = match store.lock(inputs.who) {
            Ok(l) => l,
            Err(f) => return wire::frame(&lbl, &f),
        };
        return match declaration::drop_container(&store, &pi, &lbl) {
            Ok(id) => {
                wire::out(&wire::cat(&[&id, b"\n"]));
                0
            }
            Err(rc) => rc,
        };
    }
    let _lock = match store.lock(inputs.who) {
        Ok(l) => l,
        Err(f) => return wire::frame(&lbl, &f),
    };
    let l = match live_for_write(&lbl, &store, &pc) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    if let Err(rc) = id_shape(&lbl, &pi) {
        return rc;
    }
    if let Err(rc) = fetch_record(&lbl, &store, &pc, &pi, &l) {
        return rc;
    }
    if let Err(rc) = declaration::retire_record(&store, &pc, &pi, &lbl) {
        return rc;
    }
    wire::out(&wire::cat(&[&pi, b"\n"]));
    0
}
