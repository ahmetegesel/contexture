//! ctx store search: the shared search syntax over the live containers, one row per matching
//! record, the store's own exact mode the one it answers.

use ctx_core::contract::Answer as CoreAnswer;
use ctx_core::job::{Caller, Job, StoreSearch};
use ctx_record::store::Store;
use ctx_storage::{flags, records};

use super::wire;
use crate::stream::Output;

fn usage() -> &'static [u8] {
    b"usage: ctx store search \"<query>\" [--container=<c>] [--type=<t>] [--mode=<m>] [--limit=<n>] [--json]"
}

fn says(lbl: &[u8], m: &[u8], sink: &mut Output) -> i32 {
    wire::fail(lbl, 1, b"ERR_INVALID_ARGUMENT", m, sink)
}

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let lbl = b"store search".to_vec();
    let mut json = false;
    let mut query: Option<&[u8]> = None;
    let mut container: Vec<u8> = Vec::new();
    let mut typ: Vec<u8> = Vec::new();
    let mut mode: Vec<u8> = b"exact".to_vec();
    let mut limit: Vec<u8> = b"20".to_vec();
    const FLAGS: &[flags::Flag] = &[
        flags::value(b"container"),
        flags::value(b"type"),
        flags::value(b"mode"),
        flags::value(b"limit"),
        flags::word(b"json"),
    ];
    let mut rd = flags::Reader::new(FLAGS, args);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"container",
                value: Some(v),
                ..
            }) => container = v.to_vec(),
            Ok(flags::Item::Flag {
                name: b"type",
                value: Some(v),
                ..
            }) => typ = v.to_vec(),
            Ok(flags::Item::Flag {
                name: b"mode",
                value: Some(v),
                ..
            }) => mode = v.to_vec(),
            Ok(flags::Item::Flag {
                name: b"limit",
                value: Some(v),
                ..
            }) => limit = v.to_vec(),
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => json = true,
            Ok(flags::Item::Short(s)) => {
                return says(
                    &lbl,
                    &wire::cat(&[b"unknown flag '", &wire::escape(s), b"' (", usage(), b")"]),
                    sink,
                );
            }
            Ok(flags::Item::Word(w)) => {
                if query.is_some() {
                    return says(&lbl, b"search takes one query", sink);
                }
                query = Some(w);
            }
            Ok(flags::Item::Flag { raw, .. }) | Err(raw) => {
                return says(
                    &lbl,
                    &wire::cat(&[b"unknown flag '", &wire::escape(raw), b"' (", usage(), b")"]),
                    sink,
                );
            }
        }
    }
    let Some(query) = query else {
        return says(&lbl, usage(), sink);
    };
    if query.is_empty() {
        return says(&lbl, usage(), sink);
    }
    if query.contains(&b'\n') || query.contains(&b'\r') {
        return says(&lbl, b"a query holds no newline or carriage return", sink);
    }
    if limit.is_empty() || !limit.iter().all(u8::is_ascii_digit) || limit[0] == b'0' {
        return says(
            &lbl,
            &wire::cat(&[
                b"--limit takes a positive whole number, not '",
                &wire::escape(&limit),
                b"'",
            ]),
            sink,
        );
    }
    let fanout = !ctx_storage::sys::env_bytes("CTX_SEARCH_FANOUT").is_empty();
    let store = Store::open(&inputs.opened, &inputs.edge, wire::NS);
    let migrated_live: Vec<Vec<u8>> = match wire::migrated_declarations(&store, &lbl, sink) {
        Ok(v) => v
            .into_iter()
            .filter(|(_, raw)| {
                records::parse(raw)
                    .map(|rec| rec.value(b"state") != b"dropped")
                    .unwrap_or(true)
            })
            .map(|(name, _)| name)
            .collect(),
        Err(rc) => return rc,
    };
    let job = Job::StoreSearch(StoreSearch {
        caller: Caller::default(),
        query: query.to_vec(),
        container: container.clone(),
        etype: typ.clone(),
        mode: mode.clone(),
        fanout,
        migrated_live,
    });
    let found = match wire::job(inputs, &job) {
        wire::Ran::Answered { answer, .. } => match *answer {
            CoreAnswer::StoreSearched { rows } => rows,
            _ => return 2,
        },
        wire::Ran::Refused(r) => return crate::unit_verbs::wire::refused(&r, sink),
        wire::Ran::Failed { rc, err } => {
            sink.err(&err);
            return rc;
        }
    };
    render(query, &limit, json, &found, sink)
}

fn render(
    query: &[u8],
    limit: &[u8],
    json: bool,
    found: &[ctx_core::contract::StoreRow],
    sink: &mut Output,
) -> i32 {
    let lim: usize = String::from_utf8_lossy(limit).parse().unwrap_or(usize::MAX);
    let total = found.len();
    let shown = total.min(lim);
    let mut out = Vec::new();
    if json {
        out.extend_from_slice(b"{\"query\":");
        out.extend_from_slice(&records::jesc(query));
        out.extend_from_slice(b",\"mode\":\"exact\",\"total\":");
        out.extend_from_slice(total.to_string().as_bytes());
        out.extend_from_slice(b",\"rows\":[");
        for (i, row) in found.iter().take(shown).enumerate() {
            if i > 0 {
                out.push(b',');
            }
            out.extend_from_slice(b"{\"module\":\"store\",\"container\":");
            out.extend_from_slice(&records::jesc(&row.container));
            out.extend_from_slice(b",\"type\":");
            out.extend_from_slice(&records::jesc(&row.container));
            out.extend_from_slice(b",\"id\":");
            out.extend_from_slice(&records::jesc(&row.id));
            out.extend_from_slice(b",\"address\":");
            out.extend_from_slice(&records::jesc(&wire::cat(&[
                b"store#",
                &row.container,
                b"/",
                &row.id,
            ])));
            out.extend_from_slice(b",\"snippet\":");
            out.extend_from_slice(&records::jesc(&row.snippet));
            out.extend_from_slice(b",\"read\":");
            out.extend_from_slice(&records::jesc(&wire::cat(&[
                b"ctx store get ",
                &row.container,
                b"/",
                &row.id,
            ])));
            out.push(b'}');
        }
        out.extend_from_slice(b"]}\n");
        wire::out(&out, sink);
        return 0;
    }
    out.extend_from_slice(&wire::cat(&[
        b"search \"",
        query,
        b"\": ",
        total.to_string().as_bytes(),
        if total == 1 { b" match" } else { b" matches" },
    ]));
    out.extend_from_slice(&wire::cat(&[
        b", ",
        shown.to_string().as_bytes(),
        b" shown",
    ]));
    out.push(b'\n');
    for row in found.iter().take(shown) {
        out.extend_from_slice(&wire::cat(&[
            b"  ",
            &row.container,
            b" store#",
            &row.container,
            b"/",
            &row.id,
            b": ",
            &row.snippet,
            b"\n",
        ]));
    }
    out.extend_from_slice(b"read one: ctx store get <container>/<id> (the address after store#)\n");
    wire::out(&out, sink);
    0
}
