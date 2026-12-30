//! ctx store check: every record named against its container's current declaration, or what
//! the store's storage holds beyond its keys, swept on the human's word.

use ctx_core::contract::{Answer, StoreCheckForm};
use ctx_core::job::{Caller, Job, StoreCheck, StoreCheckContainer};
use ctx_core::store_check::{classify_store_leftovers, StoreLeftovers};
use ctx_record::store::Store;
use ctx_storage::flags;
use ctx_storage::sys::{dirname, exists, is_file, mkdir_p, move_entry, path_of, remove_file};

use crate::stream::Output;
use crate::views;

use super::wire::{self, Ran};

const USAGE: &[u8] =
    b"usage: ctx store check <container> [--declaration=<file>] | --leftovers [--sweep [--dry-run] [--delete]]";

fn usage(lbl: &[u8], sink: &mut Output) -> i32 {
    wire::fail(lbl, 1, b"ERR_INVALID_ARGUMENT", USAGE, sink)
}

/// The store namespace's declared container names and the leftovers its records hold beyond
/// them: records of no declared container and stray files under a declared container. The
/// declaration container and the reserved declaration and trace areas are never leftovers.
fn store_leftovers(
    inputs: &crate::inputs::Inputs,
    lbl: &[u8],
    sink: &mut Output,
) -> Result<StoreLeftovers, i32> {
    let store = Store::open(&inputs.opened, &inputs.edge, wire::NS);
    let keys = match store.list_checked(b"") {
        Ok(v) => v,
        Err(f) => return Err(wire::frame(lbl, &f, sink)),
    };
    let refs: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
    let values = match store.get_many(&refs) {
        Ok(v) => v,
        Err(f) => return Err(wire::frame(lbl, &f, sink)),
    };
    let migrated = wire::migrated_declarations(&store, lbl, sink)?;
    let mut declared: Vec<Vec<u8>> = Vec::new();
    for (name, raw) in migrated {
        let dropped = ctx_core::store_text::parse(&raw)
            .map(|r| r.value(b"state") == b"dropped")
            .unwrap_or(false);
        if !dropped {
            declared.push(name);
        }
    }
    for (i, key) in keys.iter().enumerate() {
        let Some(rest) = key.strip_prefix(b"containers/") else {
            continue;
        };
        if rest.contains(&b'/') || !wire::word_ok(rest) {
            continue;
        }
        let dropped = values
            .get(i)
            .and_then(|v| v.as_ref())
            .and_then(|raw| ctx_core::store_text::parse(raw).ok())
            .map(|r| r.value(b"state") == b"dropped")
            .unwrap_or(false);
        if !dropped && !declared.iter().any(|d| d.as_slice() == rest) {
            declared.push(rest.to_vec());
        }
    }
    Ok(classify_store_leftovers(&keys, &values, &declared))
}

/// Move or delete the store's record leftovers into the standard sweep backup tree
/// (`sweep-<stamp>/store/root/<key>`), then remove the folders their removal leaves empty.
fn apply_store_record_sweep(
    root: &[u8],
    leftovers: &StoreLeftovers,
    del: bool,
    stamp: &[u8],
) -> Result<(), Vec<u8>> {
    let store_dir = wire::cat(&[root, b"/.contexture/store"]);
    let keys = leftovers.keys();
    for key in &keys {
        let src = wire::cat(&[&store_dir, b"/", key]);
        if !is_file(&src) {
            continue;
        }
        if del {
            if !remove_file(&src) {
                return Err(wire::cat(&[b"could not delete the record ", key]));
            }
        } else {
            let dst = wire::cat(&[
                root,
                b"/.contexture/backups/sweep-",
                stamp,
                b"/store/root/",
                key,
            ]);
            let parent = dirname(&dst).to_vec();
            if !mkdir_p(&parent) {
                return Err(wire::cat(&[
                    b"could not make the backup folder for the record ",
                    key,
                ]));
            }
            if exists(&dst) {
                return Err(wire::cat(&[
                    b"the backup already holds the place of the record ",
                    key,
                ]));
            }
            if !move_entry(&src, &dst) {
                return Err(wire::cat(&[b"could not move the record ", key]));
            }
        }
    }
    for key in &keys {
        let src = wire::cat(&[&store_dir, b"/", key]);
        let mut dir = dirname(&src).to_vec();
        while dir.len() > store_dir.len() && dir.starts_with(&store_dir) {
            if std::fs::remove_dir(path_of(&dir)).is_err() {
                break;
            }
            dir = dirname(&dir).to_vec();
        }
    }
    Ok(())
}

/// One stray file under a declared container: its key and the reason it is no record.
type StrayFile = (Vec<u8>, Vec<u8>);

/// The files under one container that are no record, named by their key with the reason: a
/// malformed id or bytes that are not a record.
fn container_strays(
    store: &Store,
    container: &[u8],
    lbl: &[u8],
    sink: &mut Output,
) -> Result<Vec<StrayFile>, i32> {
    let prefix = wire::cat(&[container, b"/"]);
    let keys = match store.list_checked(&prefix) {
        Ok(v) => v,
        Err(f) => return Err(wire::frame(lbl, &f, sink)),
    };
    if keys.is_empty() {
        return Ok(Vec::new());
    }
    let refs: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
    let values = match store.get_many(&refs) {
        Ok(v) => v,
        Err(f) => return Err(wire::frame(lbl, &f, sink)),
    };
    let mut out = Vec::new();
    for (i, key) in keys.iter().enumerate() {
        let id = key
            .as_slice()
            .strip_prefix(prefix.as_slice())
            .unwrap_or(key);
        let raw = values.get(i).cloned().flatten();
        let reason: Option<Vec<u8>> = if let Some(raw) = raw.as_deref() {
            match ctx_core::store_text::parse(raw) {
                Err(e) => Some(ctx_record::refusal::store_text_body(&e.kind, e.line)),
                Ok(_) if !wire::word_ok(id) => Some(wire::cat(&[
                    b"malformed id '",
                    &wire::escape(id),
                    b"' (letters, digits, underscore, and dash, starting with a letter or digit)",
                ])),
                Ok(_) => None,
            }
        } else if !wire::word_ok(id) {
            Some(wire::cat(&[
                b"malformed id '",
                &wire::escape(id),
                b"' (letters, digits, underscore, and dash, starting with a letter or digit)",
            ]))
        } else {
            None
        };
        if let Some(r) = reason {
            out.push((key.clone(), wire::cat(&[b"not a record: ", &r])));
        }
    }
    Ok(out)
}

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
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
        let stamp = if sweep && !dry && !del {
            Some(wire::cat(&[
                &inputs.datetime,
                b"-",
                inputs.who.to_string().as_bytes(),
            ]))
        } else {
            None
        };
        if let Some(s) = &stamp {
            sweep_args.push(wire::cat(&[b"--stamp=", s]));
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
        let left = match store_leftovers(inputs, &lbl, sink) {
            Ok(v) => v,
            Err(rc) => return rc,
        };
        let extras: Vec<(&[u8], i64, i64)> = vec![
            (
                b"record_leftovers",
                left.record_count(),
                left.record_bytes(),
            ),
            (b"declared_strays", left.stray_count(), left.stray_bytes()),
        ];
        match form {
            StoreCheckForm::Leftovers => {
                let merged = views::with_extra_leftovers(&flat, &extras, 0, None, 0);
                let text = views::leftovers_kinds(&merged);
                wire::out(&text, sink);
                return i32::from(!text.is_empty());
            }
            StoreCheckForm::Sweep => {
                if !dry {
                    let stamp_bytes = stamp.clone().unwrap_or_default();
                    if let Err(msg) =
                        apply_store_record_sweep(&inputs.root, &left, del, &stamp_bytes)
                    {
                        return wire::fail(&lbl, 2, b"ERR_STORAGE_WRITE", &msg, sink);
                    }
                }
                let count = left.record_count() + left.stray_count();
                let merged =
                    views::with_extra_leftovers(&flat, &extras, 0, stamp.as_deref(), count);
                wire::out(&views::sweep_kinds(&merged), sink);
                wire::out(&views::sweep_close_records(&[&merged]), sink);
                return 0;
            }
        }
    }
    let store = Store::open(&inputs.opened, &inputs.edge, wire::NS);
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
    let declaration = l.declaration_bytes();
    let declaration_file = if decl_file.is_empty() {
        None
    } else {
        let bytes = match std::fs::read(path_of(&decl_file)) {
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
    let strays = match container_strays(&store, &pc, &lbl, sink) {
        Ok(v) => v,
        Err(rc) => return rc,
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
    for (key, reason) in &strays {
        out.extend_from_slice(&wire::cat(&[key, b": ", reason, b"\n"]));
    }
    wire::out(&out, sink);
    i32::from(!out.is_empty())
}
