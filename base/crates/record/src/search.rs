//! The exact search rule: a case-insensitive ASCII substring of one line of the unit's searched
//! text, a column-0 comment never matching; one result per matching entity and section, in
//! record order, its snippet the first matching line, every exact result scoring 0.

use ctx_storage::flags;

use crate::engine::Engine;
use crate::model::next_kind;
use crate::store::Fail;
use crate::text::q_join;

/// One shown search result: its kind, id, section, and snippet.
type Row = (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>);

struct S<'a> {
    e: &'a Engine,
    q: Vec<u8>,
    entity: Vec<u8>,
    limit: usize,
    total: usize,
    shown: Vec<Row>,
    seen: std::collections::HashSet<(Vec<u8>, Vec<u8>, Vec<u8>)>,
    cur_type: Vec<u8>,
    cur_id: Vec<u8>,
    section: Vec<u8>,
    lane: Vec<u8>,
}

impl<'a> S<'a> {
    fn start(&mut self, section: &[u8], lane: &[u8]) {
        self.section = section.to_vec();
        self.lane = lane.to_vec();
        if lane.is_empty() {
            self.cur_type = b"session".to_vec();
            self.cur_id = self.e.unit.clone();
        } else {
            self.cur_type = b"lane".to_vec();
            self.cur_id = lane.to_vec();
        }
    }

    fn line(&mut self, t: &[u8]) {
        if t.first() == Some(&b'@')
            && t.get(1)
                .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-')
        {
            let rest = &t[1..];
            let mut ws = rest.split(|&c| c == b' ' || c == b'\t');
            let ty = ws.next().unwrap_or_default();
            let mut id = ws.next().unwrap_or_default();
            if let Some(p) = id.iter().position(|&c| c == b'(') {
                id = &id[..p];
            }
            if ty == b"task" || ty == b"finding" {
                self.cur_type = ty.to_vec();
                self.cur_id = id.to_vec();
            } else if ty == b"entry" && !self.lane.is_empty() {
                self.cur_type = b"lane_entry".to_vec();
                self.cur_id = q_join(&[&self.lane, b"/", id]);
            } else if ty == b"entry" {
                self.cur_type = b"entry".to_vec();
                self.cur_id = id.to_vec();
            } else if ty == b"anchor" && self.lane.is_empty() {
                self.cur_type = b"session".to_vec();
                self.cur_id = self.e.unit.clone();
            }
        }
        if t.first() == Some(&b'#') || !contains_ci(t, &self.q) {
            return;
        }
        if self.entity != b"all" && self.entity != self.cur_type {
            return;
        }
        let k = (
            self.cur_type.clone(),
            self.cur_id.clone(),
            self.section.clone(),
        );
        if !self.seen.insert(k) {
            return;
        }
        self.total += 1;
        if self.limit > 0 && self.shown.len() >= self.limit {
            return;
        }
        let sn = snippet(t);
        self.shown.push((
            self.cur_type.clone(),
            self.cur_id.clone(),
            self.section.clone(),
            sn,
        ));
    }

    fn text(&mut self, text: &[u8]) {
        for t in crate::text::split_text(text) {
            self.line(t);
        }
    }
}

fn snippet(t: &[u8]) -> Vec<u8> {
    let mut sn = t;
    while sn
        .first()
        .is_some_and(|&c| matches!(c, b' ' | b'\t' | b'\r' | b'\n'))
    {
        sn = &sn[1..];
    }
    while sn
        .last()
        .is_some_and(|&c| matches!(c, b' ' | b'\t' | b'\r' | b'\n'))
    {
        sn = &sn[..sn.len() - 1];
    }
    let mut i = 0;
    while i < sn.len() && (sn[i].is_ascii_uppercase() || sn[i] == b'_') {
        i += 1;
    }
    if i > 0 && sn.get(i) == Some(&b':') {
        let mut p = i + 1;
        while p < sn.len() && sn[p] == b' ' {
            p += 1;
        }
        sn = &sn[p..];
    }
    if sn.first() == Some(&b'"') && sn.last() == Some(&b'"') && sn.len() >= 2 {
        let mut s = &sn[1..sn.len() - 1];
        while s.first().is_some_and(|&c| c == b' ' || c == b'\t') {
            s = &s[1..];
        }
        while s.last().is_some_and(|&c| c == b' ' || c == b'\t') {
            s = &s[..s.len() - 1];
        }
        sn = s;
    }
    sn.to_vec()
}

fn contains_ci(hay: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    if hay.len() < needle.len() {
        return false;
    }
    (0..=hay.len() - needle.len()).any(|i| {
        hay[i..i + needle.len()]
            .iter()
            .map(|c| c.to_ascii_lowercase())
            .eq(needle.iter().copied())
    })
}

/// The record search over one or every active unit.
///
/// # Errors
///
/// Returns [`Fail`] when a flag or a mode is malformed, or a unit read refuses.
pub fn run(e: &mut Engine) -> Result<Vec<u8>, Fail> {
    let u = e.unit.clone();
    let mut limit = 20usize;
    let mut entity = b"all".to_vec();
    let mut mode = b"exact".to_vec();
    const FLAGS: &[flags::Flag] = &[
        flags::value(b"limit"),
        flags::value(b"entity"),
        flags::value(b"mode"),
    ];
    let mut rd = flags::Reader::new(FLAGS, &e.args);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"limit",
                value: Some(v),
                ..
            }) => {
                if v.is_empty() || !v.iter().all(u8::is_ascii_digit) {
                    return Err(e.refuse(
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        &q_join(&[b"--limit takes a number, 0 for every result: '", v, b"'"]),
                    ));
                }
                limit = String::from_utf8_lossy(v).parse().unwrap_or(0);
            }
            Ok(flags::Item::Flag {
                name: b"entity",
                value: Some(v),
                ..
            }) => {
                if !matches!(
                    v,
                    b"all" | b"session" | b"task" | b"entry" | b"finding" | b"lane" | b"lane_entry"
                ) {
                    return Err(e.refuse(
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        &q_join(&[
                            b"unknown entity type '",
                            v,
                            b"' (session, task, entry, finding, lane, lane_entry, all)",
                        ]),
                    ));
                }
                entity = v.to_vec();
            }
            Ok(flags::Item::Flag {
                name: b"mode",
                value: Some(v),
                ..
            }) => {
                if !v.is_empty()
                    && (!v[0].is_ascii_lowercase()
                        || !v.iter().all(|&c| {
                            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-')
                        }))
                {
                    return Err(e.refuse(
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        &q_join(&[b"malformed mode '", v, b"'"]),
                    ));
                }
                mode = v.to_vec();
            }
            Ok(flags::Item::Short(s)) => {
                return Err(e.refuse(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &q_join(&[b"unknown option '", s, b"'"]),
                ));
            }
            Ok(flags::Item::Word(w)) => {
                return Err(e.refuse(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &q_join(&[b"unknown option '", w, b"'"]),
                ));
            }
            Ok(flags::Item::Flag { raw, .. }) | Err(raw) => {
                return Err(e.refuse(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &q_join(&[b"unknown option '", raw, b"'"]),
                ));
            }
        }
    }
    if mode != b"exact" {
        return Err(e.refuse(
            1,
            b"ERR_CAPABILITY_UNSUPPORTED",
            &q_join(&[
                b"mode '",
                &mode,
                b"' is not supported; answerable modes: exact",
            ]),
        ));
    }
    e.fetch_unit_public(&u, true)?;
    let query = e.pv(b"query").unwrap_or_default();
    if !query
        .iter()
        .any(|&c| !matches!(c, b' ' | b'\t' | b'\r' | b'\n'))
    {
        return Err(e.refuse(1, b"ERR_INVALID_ARGUMENT", b"the search query is empty"));
    }
    let mut s = S {
        e,
        q: query.iter().map(|c| c.to_ascii_lowercase()).collect(),
        entity,
        limit,
        total: 0,
        shown: Vec::new(),
        seen: std::collections::HashSet::new(),
        cur_type: Vec::new(),
        cur_id: Vec::new(),
        section: Vec::new(),
        lane: Vec::new(),
    };
    for (part, sec) in [
        (&b"backlog"[..], &b"backlog"[..]),
        (b"knowledge", b"knowledge"),
        (b"journal", b"journal"),
    ] {
        s.start(sec, b"");
        let art = s.e.art(&u, part);
        if let Some(p) = &art.preamble {
            s.text(p);
        }
        for i in 0..art.items.len() {
            let text = crate::model::item_text(&art.items[i], next_kind(art, i));
            s.text(&text);
        }
    }
    let lanes: Vec<Vec<u8>> =
        s.e.lanes
            .iter()
            .filter(|(x, _)| x == &u)
            .map(|(_, l)| l.clone())
            .collect();
    for l in lanes {
        for (part, sec) in [
            (b"recipe".as_slice(), b"lane_recipe".as_slice()),
            (b"journal".as_slice(), b"lane_journal".as_slice()),
            (b"report".as_slice(), b"lane_report".as_slice()),
        ] {
            let sk = q_join(&[b"lane/", &l, b"/", part]);
            s.start(sec, &l);
            let art = s.e.art(&u, &sk);
            if !art.present {
                continue;
            }
            if part == b"journal" {
                if let Some(p) = &art.preamble {
                    s.text(p);
                }
                for i in 0..art.items.len() {
                    let text = crate::model::item_text(&art.items[i], next_kind(art, i));
                    s.text(&text);
                }
            } else {
                s.text(&art.bytes());
            }
        }
    }
    let mut o = q_join(&[
        b"{\"unit\":",
        &crate::text::jstr(&u),
        b",\"query\":",
        &crate::text::jstr(&query),
        b",\"mode\":\"exact\",\"total_matches\":",
        s.total.to_string().as_bytes(),
        b",\"results\":[",
    ]);
    for (i, (ty, id, sec, snip)) in s.shown.iter().enumerate() {
        if i > 0 {
            o.push(b',');
        }
        o.extend_from_slice(&q_join(&[
            b"{\"entity_type\":",
            &crate::text::jstr(ty),
            b",\"entity_id\":",
            &crate::text::jstr(id),
            b",\"section\":",
            &crate::text::jstr(sec),
            b",\"snippet\":",
            &crate::text::jstr(snip),
            b",\"score\":0}",
        ]));
    }
    o.extend_from_slice(b"]}");
    Ok(o)
}
