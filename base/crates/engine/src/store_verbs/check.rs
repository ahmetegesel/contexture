//! ctx store check: every record named against its container's current declaration, or what
//! the store's storage holds beyond its keys, swept on the human's word.

use std::io::Write;

use ctx_core::contract::{Answer, StoreCheckForm};
use ctx_core::job::{Caller, Job, StoreCheck};
use ctx_record::store::Store;
use ctx_storage::{fields, flags, records};

use crate::views;

use super::wire::{self, Ran, State};
use ctx_storage::fields::Decl;

const USAGE: &[u8] =
    b"usage: ctx store check <container> [--declaration=<file>] | --leftovers [--sweep [--dry-run] [--delete]]";

fn usage(lbl: &[u8]) -> i32 {
    wire::fail(lbl, 1, b"ERR_INVALID_ARGUMENT", USAGE)
}

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let lbl = b"store check".to_vec();
    let Some(first) = args.first() else {
        return usage(&lbl);
    };
    if matches!(
        flags::classify(first),
        flags::Kind::Flag {
            name: b"leftovers",
            value: None
        }
    ) {
        let mut sweep = false;
        let mut dry = false;
        let mut del = false;
        const FLAGS: &[flags::Flag] = &[
            flags::word(b"sweep"),
            flags::word(b"dry-run"),
            flags::word(b"delete"),
        ];
        let mut rd = flags::Reader::new(FLAGS, &args[1..]);
        while let Some(item) = rd.next_item() {
            match item {
                Ok(flags::Item::Flag {
                    name: b"sweep",
                    value: None,
                    ..
                }) if !sweep => sweep = true,
                Ok(flags::Item::Flag {
                    name: b"dry-run",
                    value: None,
                    ..
                }) if !dry => dry = true,
                Ok(flags::Item::Flag {
                    name: b"delete",
                    value: None,
                    ..
                }) if !del => del = true,
                _ => return usage(&lbl),
            }
        }
        if !sweep && (dry || del) {
            return wire::fail(
                &lbl,
                1,
                b"ERR_INVALID_ARGUMENT",
                b"--dry-run and --delete belong to --sweep, so they take it",
            );
        }
        let mut sweep_args: Vec<Vec<u8>> = Vec::new();
        if dry {
            sweep_args.push(b"--dry-run".to_vec());
        }
        if del {
            sweep_args.push(b"--delete".to_vec());
        }
        let form = if sweep {
            StoreCheckForm::Sweep
        } else {
            StoreCheckForm::Leftovers
        };
        let job = Job::StoreCheck(StoreCheck {
            caller: Caller::default(),
            form,
            sweep_args,
        });
        let answer = match wire::job(inputs, &job) {
            Ran::Answered { answer, .. } => *answer,
            Ran::Refused(r) => return crate::unit_verbs::wire::refused(&r),
            Ran::Failed { rc, err } => {
                let _ = std::io::stderr().write_all(&err);
                return rc;
            }
        };
        let (form, upkeep) = match answer {
            Answer::Checked { form, upkeep } => (form, upkeep),
            Answer::UpkeepRefused { refusal } => return crate::unit_verbs::wire::refused(&refusal),
            _ => return 2,
        };
        let flat = match ctx_storage::json::flatten(&upkeep.answer) {
            Ok(v) => v,
            Err(_) => {
                let message: &[u8] = match form {
                    StoreCheckForm::Leftovers => b"the leftovers answer is malformed",
                    StoreCheckForm::Sweep => b"the sweep answer is malformed",
                };
                return wire::fail(&lbl, 2, b"ERR_STORAGE_READ", message);
            }
        };
        match form {
            StoreCheckForm::Leftovers => {
                let text = views::leftovers_kinds(&flat);
                wire::out(&text);
                return i32::from(!text.is_empty());
            }
            StoreCheckForm::Sweep => {
                wire::out(&views::sweep_kinds(&flat));
                wire::out(&views::sweep_close(&[&flat]));
                return 0;
            }
        }
    }
    let store = Store::open(root, wire::NS);
    if first.first() == Some(&b'-') || first.contains(&b'/') {
        return usage(&lbl);
    }
    let pc = first.clone();
    let mut decl_file: Vec<u8> = Vec::new();
    for a in &args[1..] {
        if let Some(v) = a.strip_prefix(b"--declaration=") {
            if v.is_empty() || !decl_file.is_empty() {
                return usage(&lbl);
            }
            decl_file = v.to_vec();
        } else {
            return usage(&lbl);
        }
    }
    if !wire::word_ok(&pc) {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            &wire::cat(&[
                b"malformed container name '",
                &wire::escape(&pc),
                b"' (letters, digits, underscore, and dash, starting with a letter or digit)",
            ]),
        );
    }
    if pc == wire::CONTAINERS {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"check reads a declared container; the containers container has its fixed schema",
        );
    }
    let l = match wire::decl_load(&store, &pc, &lbl) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let decl = if decl_file.is_empty() {
        match l.state {
            State::Absent => {
                return wire::fail(
                    &lbl,
                    1,
                    b"ERR_ENTITY_NOT_FOUND",
                    &wire::cat(&[b"container '", &pc, b"' is not declared"]),
                )
            }
            State::Dropped => {
                return wire::fail(
                    &lbl,
                    1,
                    b"ERR_ENTITY_NOT_FOUND",
                    &wire::cat(&[b"container '", &pc, b"' is dropped"]),
                )
            }
            State::Live => {}
        }
        match wire::decl_of(&l, &lbl) {
            Ok(d) => d,
            Err(rc) => return rc,
        }
    } else {
        let bytes = match std::fs::read(ctx_storage::sys::path_of(&decl_file)) {
            Ok(v) => v,
            Err(_) => {
                return wire::fail(
                    &lbl,
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &wire::cat(&[
                        b"the declaration file '",
                        &wire::escape(&decl_file),
                        b"' cannot be read",
                    ]),
                )
            }
        };
        let canonical = match super::declaration::declaration(&bytes) {
            Ok(v) => v,
            Err(m) => {
                return wire::fail(
                    &lbl,
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &wire::cat(&[
                        b"the declaration file '",
                        &wire::escape(&decl_file),
                        b"': ",
                        &m,
                    ]),
                )
            }
        };
        let rec = match records::parse(&canonical) {
            Ok(r) => r,
            Err(e) => {
                return wire::fail(
                    &lbl,
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &records::malformed_message(&e),
                )
            }
        };
        match Decl::parse(&rec.values(b"fields")) {
            Ok(d) => d,
            Err(r) => return wire::fail(&lbl, 1, b"ERR_INVALID_ARGUMENT", &r.message),
        }
    };
    let keys = match wire::keys(&store, &wire::cat(&[&pc, b"/"]), &lbl) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let refs: Vec<&[u8]> = keys.iter().map(|k| k.as_slice()).collect();
    let values = match store.get_many(&refs) {
        Ok(v) => v,
        Err(f) => return wire::frame(&lbl, &f),
    };
    let mut out = Vec::new();
    let mut bad = false;
    for (i, k) in keys.iter().enumerate() {
        let raw = values.get(i).cloned().flatten().unwrap_or_default();
        let core = records::parse(&raw).map(|mut r| {
            r.remove(b"ref");
            r
        });
        let core = match core {
            Ok(r) => r.emit(&[]),
            Err(e) => {
                return wire::fail(
                    &lbl,
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &records::malformed_message(&e),
                )
            }
        };
        let lines = match fields::conforms(&decl, &core) {
            Ok(v) => v,
            Err(f) => return wire::fail(&lbl, 1, f.code.as_bytes(), &f.message),
        };
        if lines.is_empty() {
            continue;
        }
        bad = true;
        for line in lines.split(|&c| c == b'\n') {
            if line.is_empty() {
                continue;
            }
            out.extend_from_slice(&wire::cat(&[k, b": ", line, b"\n"]));
        }
    }
    wire::out(&out);
    i32::from(bad)
}
