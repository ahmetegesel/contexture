//! ctx unit entry: one journal entry's block, the journal's entry list, and an entry's closure.

use std::collections::HashMap;

use ctx_record::views::Inputs;
use ctx_storage::flags;

use std::io::Write;

use super::wire::{self, line, unknown};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let Some(sub) = args.first() else {
        return wire::usage(&[
            b"usage: ctx unit entry <subcommand> <unit> [args...]",
            b"subcommands: show, list, closure",
        ]);
    };
    let rest = &args[1..];
    match sub.as_slice() {
        b"show" | b"closure" => one(root, sub, rest),
        b"list" => list(root, rest),
        other => {
            line(&wire::cat(&[
                b"entry: error: unknown subcommand '",
                other,
                b"' (show, list, closure) (ERR_INVALID_ARGUMENT)",
            ]));
            1
        }
    }
}

fn one(root: &[u8], sub: &[u8], rest: &[Vec<u8>]) -> i32 {
    let label = wire::cat(&[b"entry ", sub]);
    let Some(unit) = rest.first() else {
        line(&wire::cat(&[&label[..], b": error: missing unit argument"]));
        return 1;
    };
    if wire::unit_ok(&label, unit) != 0 {
        return 1;
    }
    let Some(slug) = rest.get(1) else {
        line(&wire::cat(&[&label[..], b": error: missing entry slug"]));
        return 1;
    };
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
            Ok(flags::Item::Short(s)) => return unknown(&label, s),
            Ok(flags::Item::Word(w)) => return unknown(&label, w),
            Ok(flags::Item::Flag { raw, .. }) => return unknown(&label, raw),
            Err(raw) => return unknown(&label, raw),
        }
    }
    let (func, view): (&[u8], &[u8]) = if sub == b"show" {
        (b"entry.get", b"entry_show")
    } else {
        (b"entry.closure", b"closure")
    };
    let a = wire::call(root, func, unit, std::slice::from_ref(slug), HashMap::new());
    if a.rc != 0 {
        return wire::through(&a);
    }
    if json {
        return wire::ok(&a, &a.out);
    }
    let inp = Inputs {
        view: view.to_vec(),
        ..Inputs::default()
    };
    match wire::view(&a.out, &inp) {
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

fn list(root: &[u8], rest: &[Vec<u8>]) -> i32 {
    let Some(unit) = rest.first() else {
        line(b"entry list: error: missing unit argument");
        return 1;
    };
    if wire::unit_ok(b"entry list", unit) != 0 {
        return 1;
    }
    let mut json = false;
    let mut cargs = Vec::new();
    const FLAGS: &[flags::Flag] = &[
        flags::word(b"json"),
        flags::value(b"anchor"),
        flags::value(b"group"),
    ];
    let mut rd = flags::Reader::new(FLAGS, &rest[1..]);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => json = true,
            Ok(flags::Item::Flag {
                raw,
                name: b"anchor",
                value: Some(v),
            }) => {
                if !v.is_empty() {
                    cargs.push(raw.to_vec());
                }
            }
            Ok(flags::Item::Flag {
                raw,
                name: b"group",
                value: Some(v),
            }) => {
                if !v.is_empty() {
                    cargs.push(raw.to_vec());
                }
            }
            Ok(flags::Item::Short(s)) => return unknown(b"entry list", s),
            Ok(flags::Item::Word(w)) => return unknown(b"entry list", w),
            Ok(flags::Item::Flag { raw, .. }) => return unknown(b"entry list", raw),
            Err(raw) => return unknown(b"entry list", raw),
        }
    }
    let a = wire::call(root, b"entry.list", unit, &cargs, HashMap::new());
    if a.rc != 0 {
        return wire::through(&a);
    }
    if json {
        return wire::ok(&a, &a.out);
    }
    let inp = Inputs {
        view: b"entry_list".to_vec(),
        ..Inputs::default()
    };
    match wire::view(&a.out, &inp) {
        Ok(r) => wire::ok(&a, &r.out),
        Err(rc) => rc,
    }
}
