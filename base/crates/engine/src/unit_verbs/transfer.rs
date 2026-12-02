//! ctx unit transfer: the open tasks, findings, and journal entries one unit moves to another,
//! its plan and outside rows rendered over the record engine's answer.

use std::io::Write;

use ctx_record::views::Inputs;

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

pub fn run(root: &[u8], args: &[Vec<u8>]) -> i32 {
    type Artifacts = (Vec<Vec<u8>>, Vec<Vec<u8>>, Vec<Vec<u8>>, Vec<Vec<u8>>);
    let (mut src, mut tgt) = (Vec::new(), Vec::new());
    let (mut tasks, mut findings, mut entries, mut groups): Artifacts =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut dry = false;
    let mut npos = 0;
    for a in args {
        if let Some(v) = a.strip_prefix(b"--task=") {
            if !wire::slug_ok(v) {
                return bad(&cat(&[b"malformed task slug '", v, b"'"]));
            }
            add(&mut tasks, v);
        } else if let Some(v) = a.strip_prefix(b"--entry=") {
            if !wire::slug_ok(v) {
                return bad(&cat(&[b"malformed entry slug '", v, b"'"]));
            }
            add(&mut entries, v);
        } else if let Some(v) = a.strip_prefix(b"--group=") {
            if !wire::slug_ok(v) {
                return bad(&cat(&[b"malformed group '", v, b"'"]));
            }
            add(&mut groups, v);
        } else if let Some(v) = a.strip_prefix(b"--finding=") {
            if !name_ok(v) {
                return bad(&cat(&[b"malformed finding NAME '", v, b"'"]));
            }
            add(&mut findings, v);
        } else if a == b"--dry-run" {
            dry = true;
        } else if a.first() == Some(&b'-') {
            return unknown(b"transfer", a);
        } else {
            npos += 1;
            match npos {
                1 => src = a.clone(),
                2 => tgt = a.clone(),
                _ => return unknown(b"transfer", a),
            }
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
