//! ctx lane report: the subagent lane's report read or written whole, the body read from
//! stdin when no --body is given.

use std::io::{IsTerminal, Read};

use ctx_record::views::Inputs;
use ctx_storage::{flags, records};

use crate::unit_verbs::wire::{self, cat, line};
use crate::unit_verbs::write_wire;

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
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
    const FLAGS: &[flags::Flag] = &[flags::word(b"json"), flags::value(b"body")];
    let mut rd = flags::Reader::new(FLAGS, &args[2..]);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => json = true,
            Ok(flags::Item::Short(b"-b")) => {
                if let Some(v) = rd.raw() {
                    body = v.to_vec();
                }
            }
            Ok(flags::Item::Flag {
                name: b"body",
                value: Some(v),
                ..
            }) => body = v.to_vec(),
            Ok(flags::Item::Short(s)) => return wire::unknown(&lbl, s),
            Ok(flags::Item::Word(w)) => return wire::unknown(&lbl, w),
            Ok(flags::Item::Flag { raw, .. }) => return wire::unknown(&lbl, raw),
            Err(raw) => return wire::unknown(&lbl, raw),
        }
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
