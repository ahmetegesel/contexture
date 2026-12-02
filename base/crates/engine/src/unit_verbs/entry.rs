//! ctx unit entry: one journal entry's block, the journal's entry list, and an entry's closure.

use std::collections::HashMap;

use ctx_record::views::Inputs;

use std::io::Write;

use super::wire::{self, line, unknown};

pub fn run(root: &[u8], args: &[Vec<u8>]) -> i32 {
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
    for a in &rest[2..] {
        if a == b"--json" {
            json = true;
        } else {
            return unknown(&label, a);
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
    for a in &rest[1..] {
        if a == b"--json" {
            json = true;
        } else if let Some(v) = a.strip_prefix(b"--anchor=") {
            if !v.is_empty() {
                cargs.push(a.clone());
            }
        } else if let Some(v) = a.strip_prefix(b"--group=") {
            if !v.is_empty() {
                cargs.push(a.clone());
            }
        } else {
            return unknown(b"entry list", a);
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
