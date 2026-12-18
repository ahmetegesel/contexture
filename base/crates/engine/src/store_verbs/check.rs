//! ctx store check: every record named against its container's current declaration, or what
//! the store's storage holds beyond its keys, swept on the human's word.

use ctx_core::contract::{Answer, StoreCheckForm};
use ctx_core::job::{Caller, Job, StoreCheck, StoreCheckContainer};
use ctx_record::store::Store;
use ctx_storage::flags;

use crate::stream::Output;
use crate::views;

use super::wire::{self, Ran, State};

const USAGE: &[u8] =
    b"usage: ctx store check <container> [--declaration=<file>] | --leftovers [--sweep [--dry-run] [--delete]]";

fn usage(lbl: &[u8], sink: &mut Output) -> i32 {
    wire::fail(lbl, 1, b"ERR_INVALID_ARGUMENT", USAGE, sink)
}

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let root = &inputs.root[..];
    let lbl = b"store check".to_vec();
    let Some(first) = args.first() else {
        return usage(&lbl, sink);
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
                _ => return usage(&lbl, sink),
            }
        }
        if !sweep && (dry || del) {
            return wire::fail(
                &lbl,
                1,
                b"ERR_INVALID_ARGUMENT",
                b"--dry-run and --delete belong to --sweep, so they take it",
                sink,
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
            Ran::Refused(r) => return crate::unit_verbs::wire::refused(&r, sink),
            Ran::Failed { rc, err } => {
                sink.err(&err);
                return rc;
            }
        };
        let (form, upkeep) = match answer {
            Answer::Checked { form, upkeep } => (form, upkeep),
            Answer::UpkeepRefused { refusal } => {
                return crate::unit_verbs::wire::refused(&refusal, sink)
            }
            _ => return 2,
        };
        let flat = match ctx_storage::json::flatten(&upkeep.answer) {
            Ok(v) => v,
            Err(_) => {
                let message: &[u8] = match form {
                    StoreCheckForm::Leftovers => b"the leftovers answer is malformed",
                    StoreCheckForm::Sweep => b"the sweep answer is malformed",
                };
                return wire::fail(&lbl, 2, b"ERR_STORAGE_READ", message, sink);
            }
        };
        match form {
            StoreCheckForm::Leftovers => {
                let text = views::leftovers_kinds(&flat);
                wire::out(&text, sink);
                return i32::from(!text.is_empty());
            }
            StoreCheckForm::Sweep => {
                wire::out(&views::sweep_kinds(&flat), sink);
                wire::out(&views::sweep_close(&[&flat]), sink);
                return 0;
            }
        }
    }
    let store = Store::open(root, wire::NS);
    if first.first() == Some(&b'-') || first.contains(&b'/') {
        return usage(&lbl, sink);
    }
    let pc = first.clone();
    let mut decl_file: Vec<u8> = Vec::new();
    for a in &args[1..] {
        if let Some(v) = a.strip_prefix(b"--declaration=") {
            if v.is_empty() || !decl_file.is_empty() {
                return usage(&lbl, sink);
            }
            decl_file = v.to_vec();
        } else {
            return usage(&lbl, sink);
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
            sink,
        );
    }
    if pc == wire::CONTAINERS {
        return wire::fail(
            &lbl,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"check reads a declared container; the containers container has its fixed schema",
            sink,
        );
    }
    let l = match wire::decl_load(&store, &pc, &lbl, sink) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let declaration = match l.state {
        State::Absent => None,
        State::Live | State::Dropped => Some(l.record.emit(&[])),
    };
    let declaration_file = if decl_file.is_empty() {
        None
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
                    sink,
                )
            }
        };
        match super::declaration::declaration(&bytes) {
            Ok(v) => Some(v),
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
                    sink,
                )
            }
        }
    };
    let job = Job::StoreCheckContainer(StoreCheckContainer {
        caller: Caller::default(),
        container: pc.clone(),
        declaration,
        declaration_file,
    });
    let answer = match wire::job(inputs, &job) {
        Ran::Answered { answer, .. } => *answer,
        Ran::Refused(r) => return crate::unit_verbs::wire::refused(&r, sink),
        Ran::Failed { rc, err } => {
            sink.err(&err);
            return rc;
        }
    };
    let rows = match answer {
        Answer::StoreChecked { rows, .. } => rows,
        _ => return 2,
    };
    let mut out = Vec::new();
    for row in rows {
        for violation in &row.violations {
            out.extend_from_slice(&wire::cat(&[
                &row.key,
                b": ",
                &ctx_record::refusal::store_violation_line(violation),
            ]));
        }
    }
    wire::out(&out, sink);
    i32::from(!out.is_empty())
}
