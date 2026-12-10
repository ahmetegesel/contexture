//! ctx lane show: a lane's recipe, journal, or report as stored, the journal as its preamble
//! and every item's span.

use std::collections::HashMap;

use ctx_record::views::Inputs;
use ctx_storage::flags;

use crate::unit_verbs::wire::{self, cat, line};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let lbl = b"lane show".to_vec();
    if args.len() < 2 {
        line(b"usage: ctx lane show <unit> <lane-slug> [recipe|journal|report] [--json]");
        return 1;
    }
    let unit = args[0].clone();
    if !wire::slug_ok(&unit) {
        line(&cat(&[
            b"lane show: error: malformed unit '",
            &unit,
            b"' (ERR_INVALID_ARGUMENT)",
        ]));
        return 1;
    }
    let lane = args[1].clone();
    if !wire::slug_ok(&lane) {
        line(&cat(&[
            b"lane show: error: malformed lane '",
            &lane,
            b"' (ERR_INVALID_ARGUMENT)",
        ]));
        return 1;
    }
    let mut artifact: &[u8] = b"report";
    let mut json = false;
    for a in &args[2..] {
        match flags::classify(a) {
            flags::Kind::Flag {
                name: b"json",
                value: None,
            } => json = true,
            flags::Kind::Word(w) if w.starts_with(b"recipe") => artifact = b"recipe",
            flags::Kind::Word(w) if w.starts_with(b"journal") => artifact = b"journal",
            flags::Kind::Word(w) if w.starts_with(b"report") => artifact = b"report",
            _ => return wire::unknown(&lbl, a),
        }
    }
    let a = wire::call(
        root,
        b"lane.get",
        &unit,
        &[lane.clone(), artifact.to_vec()],
        HashMap::new(),
    );
    if a.rc != 0 {
        return wire::through(&a);
    }
    if json {
        wire::out(&a.out);
    } else {
        let view: &[u8] = if artifact == b"journal" {
            b"lane_journal"
        } else {
            b"lane_doc"
        };
        let inp = Inputs {
            view: view.to_vec(),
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
