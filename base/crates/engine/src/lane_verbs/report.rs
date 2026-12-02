//! ctx lane report: the subagent lane's report read or written whole, the body read from
//! stdin when no --body is given.

use std::io::{IsTerminal, Read};

use ctx_record::views::Inputs;
use ctx_storage::records;

use crate::unit_verbs::wire::{self, cat, line};
use crate::unit_verbs::write_wire;

pub fn run(root: &[u8], args: &[Vec<u8>]) -> i32 {
    let lbl = b"lane report".to_vec();
    if args.len() < 2 {
        line(b"usage: ctx lane report <unit> <lane-slug> [--body=\"...\" | stdin] [--json]");
        return 1;
    }
    let unit = args[0].clone();
    if !wire::slug_ok(&unit) {
        line(&cat(&[
            b"lane report: error: malformed unit '",
            &unit,
            b"' (ERR_INVALID_ARGUMENT)",
        ]));
        return 1;
    }
    let lane = args[1].clone();
    if !wire::slug_ok(&lane) {
        line(&cat(&[
            b"lane report: error: malformed lane '",
            &lane,
            b"' (ERR_INVALID_ARGUMENT)",
        ]));
        return 1;
    }
    let mut body: Vec<u8> = Vec::new();
    let mut json = false;
    let mut i = 2;
    while i < args.len() {
        let a = args[i].as_slice();
        match a {
            b"--json" => json = true,
            b"-b" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    body = v.clone();
                }
            }
            _ => {
                if let Some(v) = a.strip_prefix(b"--body=") {
                    body = v.to_vec();
                } else {
                    return wire::unknown(&lbl, a);
                }
            }
        }
        i += 1;
    }
    if body.is_empty() && !std::io::stdin().is_terminal() {
        let mut raw = Vec::new();
        if std::io::stdin().read_to_end(&mut raw).is_err() {
            line(b"lane report: error: cannot read the report on stdin");
            return 2;
        }
        body = raw;
    }
    if !body.is_empty() {
        if body.contains(&0) {
            line(b"lane report: error: the report holds a NUL byte (ERR_INVALID_ARGUMENT)");
            return 1;
        }
        if !records::utf8_ok(&body) {
            line(b"lane report: error: the report is not valid UTF-8 (ERR_INVALID_ARGUMENT)");
            return 1;
        }
        while body.last() == Some(&b'\n') {
            body.pop();
        }
    }
    if !body.is_empty() {
        body.push(b'\n');
        let a = wire::call_doc(
            root,
            b"lane.write_report",
            &unit,
            std::slice::from_ref(&lane),
            body,
        );
        if a.rc != 0 {
            return wire::through(&a);
        }
        if json {
            wire::out(&a.out);
        } else {
            let bytes = write_wire::field(&a.out, b"bytes");
            wire::out(&cat(&[
                b"lane report written: ",
                &lane,
                b" in ",
                &unit,
                b" (",
                &bytes,
                b" bytes)\n",
            ]));
        }
        let _ = std::io::Write::write_all(&mut std::io::stderr(), &a.err);
        return 0;
    }
    let a = wire::call(
        root,
        b"lane.get",
        &unit,
        &[lane.clone(), b"report".to_vec()],
        std::collections::HashMap::new(),
    );
    if a.rc != 0 {
        return wire::through(&a);
    }
    if json {
        wire::out(&a.out);
    } else {
        let inp = Inputs {
            view: b"lane_doc".to_vec(),
            ..Inputs::default()
        };
        match wire::view(&a.out, &inp) {
            Ok(r) => wire::out(&r.out),
            Err(rc) => return rc,
        }
    }
    let _ = std::io::Write::write_all(&mut std::io::stderr(), &a.err);
    0
}
