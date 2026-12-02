//! ctx lane record: an append-only lane journal event, its refs, and its thread, isolated
//! from the unit's main journal.

use crate::unit_verbs::refs_wire;
use crate::unit_verbs::wire::{self, cat, line};
use crate::unit_verbs::write_wire::{self, Payload};

pub fn run(root: &[u8], args: &[Vec<u8>]) -> i32 {
    let lbl = b"lane record".to_vec();
    if args.len() < 2 {
        line(b"usage: ctx lane record <unit> <lane-slug> --what=\"...\" [--slug=...] [--thread=...] [--ref=...]");
        return 1;
    }
    let unit = args[0].clone();
    if !wire::slug_ok(&unit) {
        return fail(&lbl, &cat(&[b"malformed unit '", &unit, b"'"]));
    }
    let lane = args[1].clone();
    if !wire::slug_ok(&lane) {
        return fail(&lbl, &cat(&[b"malformed lane '", &lane, b"'"]));
    }
    let mut what: Vec<u8> = Vec::new();
    let mut slug: Vec<u8> = Vec::new();
    let mut thread: Vec<u8> = b"none".to_vec();
    let mut json = false;
    let mut refs: Vec<Vec<u8>> = Vec::new();
    let mut positional = 0;
    let mut i = 2;
    while i < args.len() {
        let a = args[i].as_slice();
        match a {
            b"-w" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    what = v.clone();
                }
            }
            b"-s" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    slug = v.clone();
                }
            }
            b"-t" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    thread = v.clone();
                }
            }
            b"-r" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    refs.push(v.clone());
                }
            }
            b"--json" => json = true,
            _ => {
                if let Some(v) = a.strip_prefix(b"--what=") {
                    what = v.to_vec();
                } else if let Some(v) = a.strip_prefix(b"--slug=") {
                    slug = v.to_vec();
                } else if let Some(v) = a.strip_prefix(b"--thread=") {
                    thread = v.to_vec();
                } else if let Some(v) = a.strip_prefix(b"--ref=") {
                    refs.push(v.to_vec());
                } else if a.first() == Some(&b'-') {
                    return wire::unknown(&lbl, a);
                } else {
                    positional += 1;
                    if positional > 1 {
                        return wire::unknown(&lbl, a);
                    }
                    if what.is_empty() {
                        what = a.to_vec();
                    }
                }
            }
        }
        i += 1;
    }
    if what.is_empty() {
        line(b"lane record: error: missing required --what parameter");
        return 1;
    }
    for v in [&what, &thread, &slug] {
        if v.contains(&b'\r') {
            line(b"ERROR: embedded carriage return in a field value (the dialect is LF)");
            return 1;
        }
    }
    for (f, v) in [
        (b"--what".as_slice(), &what),
        (b"--thread", &thread),
        (b"--slug", &slug),
    ] {
        if v.contains(&b'\n') {
            line(&cat(&[b"ERROR: embedded newline in ", f, b" (one line)"]));
            return 1;
        }
    }
    if thread.is_empty() || thread == b"true" || thread == b"false" {
        line(&cat(&[
            b"ERROR: THREAD malformed: [",
            &thread,
            b"] (what the lane awaits, or none)",
        ]));
        return 1;
    }
    for r in &refs {
        if r.contains(&b'\r') {
            line(b"ERROR: embedded carriage return in a field value (the dialect is LF)");
            return 1;
        }
        if r.contains(&b'\n') {
            line(b"ERROR: embedded newline in --ref (one line)");
            return 1;
        }
        if let Some(rc) = refs_wire::ok(root, &lbl, r, &unit) {
            return rc;
        }
    }
    if let Some(rc) = refs_wire::exist(root, &lbl, &refs) {
        return rc;
    }
    if !slug.is_empty() && !wire::slug_ok(&slug) {
        line(&cat(&[
            b"lane record: error: malformed entry slug '",
            &slug,
            b"' (ERR_INVALID_ARGUMENT)",
        ]));
        return 1;
    }

    let mut p = Payload::new(&lbl);
    let mut staged = p.kv(root, b"what", &what);
    if staged.is_ok() {
        staged = p.kv(root, b"thread", &thread);
    }
    let listed: Vec<&[u8]> = refs.iter().map(|r| r.as_slice()).collect();
    if staged.is_ok() {
        staged = p.list(root, b"refs", &listed);
    }
    if !slug.is_empty() && staged.is_ok() {
        staged = p.kv(root, b"slug", &slug);
    }
    if staged.is_ok() {
        staged = p.kv(root, b"date", &write_wire::today());
    }
    if staged.is_ok() {
        staged = p.kv(root, b"epoch", &write_wire::epoch());
    }
    if let Err(rc) = staged {
        return rc;
    }
    let a = wire::call(
        root,
        b"lane.record",
        &unit,
        std::slice::from_ref(&lane),
        p.into_map(),
    );
    if a.rc != 0 {
        return wire::through(&a);
    }
    if json {
        wire::out(&a.out);
    } else {
        let recorded = write_wire::field(&a.out, b"entry.slug");
        wire::out(&cat(&[
            b"lane entry recorded: ",
            &recorded,
            b" in ",
            &unit,
            b"/",
            &lane,
            b"\n",
        ]));
    }
    let _ = std::io::Write::write_all(&mut std::io::stderr(), &a.err);
    0
}

fn fail(lbl: &[u8], m: &[u8]) -> i32 {
    line(&crate::refuse::body(lbl, Some(b"ERR_INVALID_ARGUMENT"), m));
    1
}
