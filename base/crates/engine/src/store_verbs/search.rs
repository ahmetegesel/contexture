//! ctx store search: the shared search syntax over the live containers, one row per matching
//! record, the store's own exact mode the one it answers.

use ctx_record::store::Store;
use ctx_storage::{flags, records};

use super::wire;

fn usage() -> &'static [u8] {
    b"usage: ctx store search \"<query>\" [--container=<c>] [--type=<t>] [--mode=<m>] [--limit=<n>] [--json]"
}

fn says(lbl: &[u8], m: &[u8]) -> i32 {
    wire::fail(lbl, 1, b"ERR_INVALID_ARGUMENT", m)
}

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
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
                );
            }
            Ok(flags::Item::Word(w)) => {
                if query.is_some() {
                    return says(&lbl, b"search takes one query");
                }
                query = Some(w);
            }
            Ok(flags::Item::Flag { raw, .. }) | Err(raw) => {
                return says(
                    &lbl,
                    &wire::cat(&[b"unknown flag '", &wire::escape(raw), b"' (", usage(), b")"]),
                );
            }
        }
    }
    let Some(query) = query else {
        return says(&lbl, usage());
    };
    if query.is_empty() {
        return says(&lbl, usage());
    }
    if query.contains(&b'\n') || query.contains(&b'\r') {
        return says(&lbl, b"a query holds no newline or carriage return");
    }
    if limit.is_empty() || !limit.iter().all(u8::is_ascii_digit) || limit[0] == b'0' {
        return says(
            &lbl,
            &wire::cat(&[
                b"--limit takes a positive whole number, not '",
                &wire::escape(&limit),
                b"'",
            ]),
        );
    }
    let store = Store::open(root, wire::NS);
    let modes = match store.modes() {
        Ok(v) => v,
        Err(f) => return wire::frame(&lbl, &f),
    };
    let names: Vec<Vec<u8>> = modes
        .split(|&c| c == b'\n')
        .filter(|l| !l.is_empty())
        .map(|l| l.split(|&c| c == b'\t').next().unwrap_or_default().to_vec())
        .collect();
    let fanout = !ctx_storage::sys::env_bytes("CTX_SEARCH_FANOUT").is_empty();
    if !names.iter().any(|n| n == &mode) && !fanout {
        let list = names
            .iter()
            .map(|n| String::from_utf8_lossy(n).into_owned())
            .collect::<Vec<_>>()
            .join(", ");
        return says(
            &lbl,
            &wire::cat(&[
                b"mode '",
                &wire::escape(&mode),
                b"' cannot answer the store (it answers: ",
                list.as_bytes(),
                b")",
            ]),
        );
    }
    let keys = match wire::keys(&store, b"containers/", &lbl) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let refs: Vec<&[u8]> = keys.iter().map(|k| k.as_slice()).collect();
    let values = match store.get_many(&refs) {
        Ok(v) => v,
        Err(f) => return wire::frame(&lbl, &f),
    };
    let mut live: Vec<Vec<u8>> = Vec::new();
    for (i, k) in keys.iter().enumerate() {
        let raw = values.get(i).cloned().flatten().unwrap_or_default();
        let rec = records::parse(&raw).unwrap_or_default();
        if rec.value(b"state") != b"dropped" {
            live.push(k.strip_prefix(b"containers/").unwrap_or(k).to_vec());
        }
    }
    let lvl = if live.is_empty() {
        b"none".to_vec()
    } else {
        live.join(&b", "[..])
    };
    let mut allow: Vec<Vec<u8>> = live.clone();
    for narrow in [&container, &typ] {
        if narrow.is_empty() {
            continue;
        }
        if !live.iter().any(|l| l == narrow) {
            if fanout {
                allow.clear();
                continue;
            }
            if narrow.as_slice() == container.as_slice() {
                return says(
                    &lbl,
                    &wire::cat(&[
                        b"container '",
                        &wire::escape(narrow),
                        b"' is not a live container (live: ",
                        &lvl,
                        b")",
                    ]),
                );
            }
            return says(
                &lbl,
                &wire::cat(&[
                    b"type '",
                    &wire::escape(narrow),
                    b"' names no live container (the store's types are its containers: ",
                    &lvl,
                    b")",
                ]),
            );
        }
        if allow.iter().any(|l| l == narrow) {
            allow = vec![narrow.clone()];
        } else {
            allow.clear();
        }
    }
    let flat = if allow.is_empty() {
        Vec::new()
    } else {
        let ans = match store.search(query) {
            Ok(v) => v,
            Err(f) => return wire::frame(&lbl, &f),
        };
        match ctx_storage::json::flatten(&ans) {
            Ok(v) => v,
            Err(_) => {
                return wire::fail(
                    &lbl,
                    2,
                    b"ERR_STORAGE_READ",
                    b"the storage layer answered a malformed search",
                )
            }
        }
    };
    rows(&flat, query, &allow, &limit, json)
}

fn rows(flat: &[u8], query: &[u8], allow: &[Vec<u8>], limit: &[u8], json: bool) -> i32 {
    let lim: usize = String::from_utf8_lossy(limit).parse().unwrap_or(usize::MAX);
    let mut found: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let mut key: Vec<u8> = Vec::new();
    let mut snip: Vec<u8> = Vec::new();
    let mut have = false;
    for line in flat.split(|&c| c == b'\n') {
        let Some(eq) = line.iter().position(|&c| c == b'=') else {
            continue;
        };
        let path = &line[..eq];
        let value = records::unesc(&line[eq + 1..]);
        let Some(rest) = path.strip_prefix(b"results.") else {
            continue;
        };
        let Some(dot) = rest.iter().position(|&c| c == b'.') else {
            continue;
        };
        if rest[..dot].iter().any(|c| !c.is_ascii_digit()) {
            continue;
        }
        match &rest[dot + 1..] {
            b"key" => {
                if have {
                    push(&mut found, &key, &snip, allow);
                }
                key = value;
                snip.clear();
                have = true;
            }
            b"snippet" => {
                let v = value
                    .strip_prefix(b" ")
                    .map(|s| s.to_vec())
                    .unwrap_or(value);
                snip = v;
            }
            _ => {}
        }
    }
    if have {
        push(&mut found, &key, &snip, allow);
    }
    let total = found.len();
    let shown = total.min(lim);
    let mut out = Vec::new();
    if json {
        out.extend_from_slice(b"{\"query\":");
        out.extend_from_slice(&records::jesc(query));
        out.extend_from_slice(b",\"mode\":\"exact\",\"total\":");
        out.extend_from_slice(total.to_string().as_bytes());
        out.extend_from_slice(b",\"rows\":[");
        for (i, (key, snip)) in found.iter().take(shown).enumerate() {
            let (container, id) = split_key(key);
            if i > 0 {
                out.push(b',');
            }
            out.extend_from_slice(b"{\"module\":\"store\",\"container\":");
            out.extend_from_slice(&records::jesc(container));
            out.extend_from_slice(b",\"type\":");
            out.extend_from_slice(&records::jesc(container));
            out.extend_from_slice(b",\"id\":");
            out.extend_from_slice(&records::jesc(id));
            out.extend_from_slice(b",\"address\":");
            out.extend_from_slice(&records::jesc(&wire::cat(&[
                b"store#", container, b"/", id,
            ])));
            out.extend_from_slice(b",\"snippet\":");
            out.extend_from_slice(&records::jesc(snip));
            out.extend_from_slice(b",\"read\":");
            out.extend_from_slice(&records::jesc(&wire::cat(&[
                b"ctx store get ",
                container,
                b"/",
                id,
            ])));
            out.push(b'}');
        }
        out.extend_from_slice(b"]}\n");
        wire::out(&out);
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
    for (key, snip) in found.iter().take(shown) {
        let (container, id) = split_key(key);
        out.extend_from_slice(&wire::cat(&[
            b"  ", container, b" store#", container, b"/", id, b": ", snip, b"\n",
        ]));
    }
    out.extend_from_slice(b"read one: ctx store get <container>/<id> (the address after store#)\n");
    wire::out(&out);
    0
}

fn push(found: &mut Vec<(Vec<u8>, Vec<u8>)>, key: &[u8], snip: &[u8], allow: &[Vec<u8>]) {
    let (container, _) = split_key(key);
    if !allow.iter().any(|a| a == container) {
        return;
    }
    found.push((key.to_vec(), snip.to_vec()));
}

fn split_key(key: &[u8]) -> (&[u8], &[u8]) {
    match key.iter().position(|&c| c == b'/') {
        Some(p) => (&key[..p], &key[p + 1..]),
        None => (key, b""),
    }
}
