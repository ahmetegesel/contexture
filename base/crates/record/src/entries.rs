//! The journal entries: record, get, list, and closure.

use ctx_storage::flags;

use crate::engine::{ident_valid, Engine};
use crate::model::{entry_json, entryitem_json, Item, Kind};
use crate::model::{is_date, is_date_slug};
use crate::store::Fail;
use crate::text::{jbool, jstr, q_join};

impl Engine {
    // ---- entries ----
    pub(crate) fn f_entry_record(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[b"journal".to_vec()], false, false, None, 1)?;
        self.not_closed(&u)?;
        self.want_anchor(&u)?;
        let slug = match self.pv(b"slug") {
            Some(s) => {
                self.oneline(b"slug", &s)?;
                if !ident_valid(&s) {
                    return Err(self.refuse(
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        &q_join(&[b"malformed slug '", &s, b"'"]),
                    ));
                }
                if self.art(&u, b"journal").held(&s).is_some() {
                    return Err(self.refuse(
                        1,
                        b"ERR_ENTITY_EXISTS",
                        &q_join(&[b"entry '", &s, b"' already exists in unit '", &u, b"'"]),
                    ));
                }
                s
            }
            None => Vec::new(),
        };
        let what = self.need(b"what")?;
        self.oneline(b"what", &what)?;
        let group = self.pv(b"group");
        let thread = self.pv(b"thread");
        let rhythm = self.pv(b"rhythm");
        self.oneline(b"group", group.as_deref().unwrap_or_default())?;
        self.oneline(b"thread", thread.as_deref().unwrap_or_default())?;
        self.oneline(b"rhythm", rhythm.as_deref().unwrap_or_default())?;
        let know = match self.pv(b"knowledge") {
            Some(v) if v == b"true" => true,
            Some(v) if v == b"false" => false,
            Some(_) => {
                return Err(self.refuse(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    b"knowledge takes true or false",
                ))
            }
            None => false,
        };
        let refs = self.recs_refs(b"refs")?;
        self.refs_check(&refs)?;
        let mut cls: Vec<crate::model::Closer> = Vec::new();
        let finding_ref = refs.iter().any(|r| {
            r.starts_with(b"unit#")
                && r.windows(9).any(|w| w == b"/finding/")
                && r.iter().filter(|&&c| c == b'/').count() == 2
        });
        let nc = self.pv(b"closers.count").unwrap_or_else(|| b"0".to_vec());
        if nc.is_empty() || !nc.iter().all(u8::is_ascii_digit) {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"malformed closers.count"));
        }
        let n: usize = String::from_utf8_lossy(&nc).parse().unwrap_or(0);
        for c in 1..=n {
            let kind = self
                .pv(&q_join(&[b"closers.", c.to_string().as_bytes(), b".kind"]))
                .unwrap_or_default();
            if kind != b"CLOSES" && kind != b"SUPERSEDES" {
                return Err(self.refuse(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &q_join(&[
                        b"closers.",
                        c.to_string().as_bytes(),
                        b".kind takes CLOSES or SUPERSEDES",
                    ]),
                ));
            }
            let targets = self
                .plist(&q_join(&[
                    b"closers.",
                    c.to_string().as_bytes(),
                    b".targets",
                ]))?
                .unwrap_or_default();
            if targets.is_empty() {
                return Err(self.refuse(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &q_join(&[b"closers.", c.to_string().as_bytes(), b" names no target"]),
                ));
            }
            let verdict = self
                .pv(&q_join(&[
                    b"closers.",
                    c.to_string().as_bytes(),
                    b".verdict",
                ]))
                .filter(|v| !v.is_empty());
            let reason = self
                .pv(&q_join(&[
                    b"closers.",
                    c.to_string().as_bytes(),
                    b".reason",
                ]))
                .filter(|v| !v.is_empty());
            if let Some(v) = &verdict {
                if !matches!(
                    v.as_slice(),
                    b"done" | b"superseded" | b"dropped" | b"folded" | b"harvested" | b"discarded"
                ) {
                    return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"closers verdict takes done, superseded, dropped, folded, harvested, or discarded"));
                }
            }
            if let Some(r) = &reason {
                self.oneline(b"reason", r)?;
                if r.contains(&b'(') || r.contains(&b')') {
                    return Err(self.refuse(
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        b"closers reason holds a parenthesis",
                    ));
                }
            }
            if verdict.is_some() && reason.is_none() {
                return Err(self.refuse(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &q_join(&[
                        b"closers.",
                        c.to_string().as_bytes(),
                        b" carries a verdict without a reason",
                    ]),
                ));
            }
            for t in &targets {
                if !is_date_slug(t) {
                    return Err(self.refuse(
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        &q_join(&[
                            b"closers.",
                            c.to_string().as_bytes(),
                            b" target '",
                            t,
                            b"' is not a date-slug",
                        ]),
                    ));
                }
                if self.art(&u, b"journal").held(t).is_none() {
                    return Err(self.refuse(
                        1,
                        b"ERR_ENTITY_NOT_FOUND",
                        &q_join(&[b"entry '", t, b"' not found in unit '", &u, b"'"]),
                    ));
                }
                let live = self.art(&u, b"journal").live_flag(t);
                if verdict.as_deref() != Some(b"harvested")
                    && verdict.as_deref() != Some(b"discarded")
                    && live
                {
                    let vd = verdict.clone().unwrap_or_else(|| b"none".to_vec());
                    return Err(self.refuse(
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        &q_join(&[b"closer target ", t, b" carries KNOWLEDGE: true; close it harvested (with a --ref to the finding it landed) or discarded, not ", &vd]),
                    ));
                }
            }
            if verdict.as_deref() == Some(b"harvested") && !finding_ref {
                return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"a harvested closer needs a --ref naming the finding it landed, unit#<unit>/finding/<NAME>"));
            }
            cls.push(crate::model::Closer {
                kind,
                targets,
                verdict,
                reason,
                xt: None,
                line: 0,
            });
        }
        let slug = if slug.is_empty() {
            let d = self.need(b"date")?;
            let ep = self.need(b"epoch")?;
            if !is_date(&d) {
                return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"date takes YYYY-MM-DD"));
            }
            if ep.is_empty() || !ep.iter().all(u8::is_ascii_digit) {
                return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"epoch takes digits"));
            }
            self.gen_slug(&u, b"journal", &q_join(&[&d, b"-event-", &ep]))
        } else {
            slug
        };
        let anchor = self.state_of(&u).anchor;
        let it = Item {
            kind: Some(Kind::Entry),
            slug: Some(slug),
            anchor: Some(anchor),
            what: Some(what),
            group,
            rhythm,
            thread,
            know,
            refs,
            closers: cls,
            ..Default::default()
        };
        self.add_entry(&u, &it)?;
        self.stage_art(&u, b"journal")?;
        self.commit()?;
        let a = self.art(&u, b"journal");
        let last = a.items.len() - 1;
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"entry\":",
            &entry_json(a, last, false),
            b"}",
        ]))
    }

    pub(crate) fn f_entry_get(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let s = self.arg(0).to_vec();
        self.fetch_unit(&u, &[b"journal".to_vec()], false, false, None, 1)?;
        let i = self
            .art(&u, b"journal")
            .last_occurrence(&s)
            .ok_or_else(|| {
                self.refuse(
                    1,
                    b"ERR_ENTITY_NOT_FOUND",
                    &q_join(&[b"entry '", &s, b"' not found in unit '", &u, b"'"]),
                )
            })?;
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"entry\":",
            &entry_json(self.art(&u, b"journal"), i, true),
            b"}",
        ]))
    }

    pub(crate) fn f_entry_list(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        self.fetch_unit(&u, &[b"journal".to_vec()], false, false, None, 1)?;
        let mut anchor: Option<Vec<u8>> = None;
        let mut group: Option<Vec<u8>> = None;
        for a in &self.args {
            match flags::classify(a) {
                flags::Kind::Flag {
                    name: b"anchor",
                    value: Some(v),
                } => {
                    let Some(digits) = v.strip_prefix(b"A") else {
                        return Err(self.refuse(
                            1,
                            b"ERR_INVALID_ARGUMENT",
                            &q_join(&[b"unknown option '", a, b"'"]),
                        ));
                    };
                    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
                        return Err(self.refuse(
                            1,
                            b"ERR_INVALID_ARGUMENT",
                            &q_join(&[b"unknown option '", a, b"'"]),
                        ));
                    }
                    anchor = Some(v.to_vec());
                }
                flags::Kind::Flag {
                    name: b"group",
                    value: Some(v),
                } => {
                    if v.is_empty()
                        || !v[0].is_ascii_alphanumeric()
                        || !v
                            .iter()
                            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
                    {
                        return Err(self.refuse(
                            1,
                            b"ERR_INVALID_ARGUMENT",
                            &q_join(&[b"malformed group in '", a, b"'"]),
                        ));
                    }
                    group = Some(v.to_vec());
                }
                _ => {
                    return Err(self.refuse(
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        &q_join(&[b"unknown option '", a, b"'"]),
                    ));
                }
            }
        }
        let a = self.art(&u, b"journal");
        let mut o = vec![b'['];
        let mut first = true;
        for it in &a.items {
            if it.kind() != Kind::Entry {
                continue;
            }
            if anchor
                .as_ref()
                .is_some_and(|x| it.anchor.as_ref() != Some(x))
            {
                continue;
            }
            if group.as_ref().is_some_and(|x| it.group.as_ref() != Some(x)) {
                continue;
            }
            if !first {
                o.push(b',');
            }
            first = false;
            o.extend_from_slice(&entryitem_json(it));
        }
        o.push(b']');
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"entries\":",
            &o,
            b"}",
        ]))
    }

    pub(crate) fn f_entry_closure(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let s = self.arg(0).to_vec();
        self.fetch_unit(&u, &[b"journal".to_vec()], false, false, None, 1)?;
        let a = self.art(&u, b"journal");
        let last = a.last_occurrence(&s).ok_or_else(|| {
            self.refuse(
                1,
                b"ERR_ENTITY_NOT_FOUND",
                &q_join(&[b"entry '", &s, b"' not found in unit '", &u, b"'"]),
            )
        })?;
        let mut o: Vec<u8> = Vec::new();
        let mut first = true;
        for (j, it) in a.items.iter().enumerate().skip(last + 1) {
            if it.kind() != Kind::Entry {
                continue;
            }
            for c in &it.closers {
                if !c.targets.iter().any(|t| t == &s) {
                    continue;
                }
                if !first {
                    o.push(b',');
                }
                first = false;
                o.extend_from_slice(&q_join(&[
                    b"{\"by\":",
                    &jstr(it.slug()),
                    b",\"by_anchor\":",
                    &jstr(it.anchor.as_deref().unwrap_or_default()),
                    b",\"closer\":",
                    &crate::model::closer_json(c),
                    b"}",
                ]));
            }
            let _ = j;
        }
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"slug\":",
            &jstr(&s),
            b",\"occurrence\":",
            a.items[last].occurrence.to_string().as_bytes(),
            b",\"closed\":",
            jbool(a.items[last].closed_by != 0),
            b",\"closers\":[",
            &o,
            b"]}",
        ]))
    }
}
