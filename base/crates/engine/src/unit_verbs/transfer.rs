//! ctx unit transfer: the open tasks, findings, and journal entries one unit moves to another,
//! its plan and outside rows rendered over the record engine's answer.

use std::io::Write;

use ctx_record::views::Inputs;
use ctx_storage::flags;

use super::wire::{self, cat, line, unknown};
use super::write_wire;

const USAGE: &[u8] = b"ctx unit transfer <source> <target> [--task=<slug>]... [--finding=<NAME>]... [--entry=<slug>]... [--group=<token>]... [--dry-run]";

fn bad(msg: &[u8]) -> i32 {
    line(&cat(&[
        b"transfer: error: ",
        msg,
        b" (ERR_INVALID_ARGUMENT)",
    ]));
    1
}

/// xf_add: a checked selector value appended to its list once, in the order it was given.
fn add(list: &mut Vec<Vec<u8>>, v: &[u8]) {
    if !list.iter().any(|x| x == v) {
        list.push(v.to_vec());
    }
}

fn name_ok(v: &[u8]) -> bool {
    !v.is_empty()
        && (v[0].is_ascii_alphanumeric() || v[0] == b'_')
        && v.iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    type Artifacts = (Vec<Vec<u8>>, Vec<Vec<u8>>, Vec<Vec<u8>>, Vec<Vec<u8>>);
    let (mut src, mut tgt) = (Vec::new(), Vec::new());
    let (mut tasks, mut findings, mut entries, mut groups): Artifacts =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut dry = false;
    let mut npos = 0;
    const FLAGS: &[flags::Flag] = &[
        flags::value(b"task"),
        flags::value(b"entry"),
        flags::value(b"group"),
        flags::value(b"finding"),
        flags::word(b"dry-run"),
    ];
    let mut rd = flags::Reader::new(FLAGS, args);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"task",
                value: Some(v),
                ..
            }) => {
                if !wire::slug_ok(v) {
                    return bad(&cat(&[b"malformed task slug '", v, b"'"]));
                }
                add(&mut tasks, v);
            }
            Ok(flags::Item::Flag {
                name: b"entry",
                value: Some(v),
                ..
            }) => {
                if !wire::slug_ok(v) {
                    return bad(&cat(&[b"malformed entry slug '", v, b"'"]));
                }
                add(&mut entries, v);
            }
            Ok(flags::Item::Flag {
                name: b"group",
                value: Some(v),
                ..
            }) => {
                if !wire::slug_ok(v) {
                    return bad(&cat(&[b"malformed group '", v, b"'"]));
                }
                add(&mut groups, v);
            }
            Ok(flags::Item::Flag {
                name: b"finding",
                value: Some(v),
                ..
            }) => {
                if !name_ok(v) {
                    return bad(&cat(&[b"malformed finding NAME '", v, b"'"]));
                }
                add(&mut findings, v);
            }
            Ok(flags::Item::Flag {
                name: b"dry-run",
                value: None,
                ..
            }) => dry = true,
            Ok(flags::Item::Word(w)) => {
                npos += 1;
                match npos {
                    1 => src = w.to_vec(),
                    2 => tgt = w.to_vec(),
                    _ => return unknown(b"transfer", w),
                }
            }
            Ok(flags::Item::Short(s)) => return unknown(b"transfer", s),
            Err(raw) => return unknown(b"transfer", raw),
            Ok(flags::Item::Flag { .. }) => {}
        }
    }
    if npos < 2 {
        return wire::usage(&[&cat(&[b"Usage: ", USAGE]), b"help: ctx unit help transfer"]);
    }
    if wire::unit_ok(b"transfer", &src) != 0 {
        return 1;
    }
    if wire::unit_ok(b"transfer", &tgt) != 0 {
        return 1;
    }
    if src == tgt {
        return bad(&cat(&[
            b"the source and the target are the same unit '",
            &src,
            b"'",
        ]));
    }
    if tasks.is_empty() && findings.is_empty() && entries.is_empty() && groups.is_empty() {
        return bad(&cat(&[
            b"no selector: name at least one --task, --finding, --entry, or --group; usage: ",
            USAGE,
        ]));
    }
    if let Some(rc) = write_wire::scratch(root) {
        return rc;
    }
    let mut p = write_wire::Payload::new(b"transfer");
    let lists: [(&[u8], &Vec<Vec<u8>>); 4] = [
        (b"tasks", &tasks),
        (b"findings", &findings),
        (b"entries", &entries),
        (b"groups", &groups),
    ];
    for (key, values) in lists {
        let refs: Vec<&[u8]> = values.iter().map(|v| v.as_slice()).collect();
        if let Err(rc) = p.list(root, key, &refs) {
            return rc;
        }
    }
    if let Err(rc) = p.kv(root, b"date", &write_wire::today()) {
        return rc;
    }
    if let Err(rc) = p.kv(root, b"epoch", &write_wire::epoch()) {
        return rc;
    }
    let (unit, rest): (Vec<u8>, Vec<Vec<u8>>) = if dry {
        (b"--dry-run".to_vec(), vec![src.clone(), tgt.clone()])
    } else {
        (src.clone(), vec![tgt.clone()])
    };
    let a = wire::call(root, b"unit.transfer", &unit, &rest, p.into_map());
    if a.rc != 0 {
        return wire::through(&a);
    }
    match wire::view(
        &a.out,
        &Inputs {
            view: b"transfer".to_vec(),
            ..Inputs::default()
        },
    ) {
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
