//! The findings: add, update, supersede, drop, get, and list.

use crate::engine::Engine;
use crate::model::{finding_json, findingitem_json, item_text, BlockKind, Item, Kind};
use crate::store::Fail;
use crate::text::{jstr, q_join};

fn finding_name_ok(s: &[u8]) -> bool {
    !s.is_empty()
        && s[0].is_ascii_alphanumeric()
        && s.iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-'))
}

impl Engine {
    // ---- findings ----
    pub(crate) fn f_finding_add(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let n = self.arg(0).to_vec();
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[b"knowledge".to_vec()], false, false, None, 1)?;
        self.not_closed(&u)?;
        if !finding_name_ok(&n) {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"malformed finding NAME '", &n, b"'"]),
            ));
        }
        if self.art(&u, b"knowledge").find_finding(&n).is_ok() {
            return Err(self.refuse(
                1,
                b"ERR_ENTITY_EXISTS",
                &q_join(&[b"finding '", &n, b"' already exists in unit '", &u, b"'"]),
            ));
        }
        let sp = self.pv(b"supersedes").filter(|v| !v.is_empty());
        if let Some(sp) = &sp {
            self.oneline(b"supersedes", sp)?;
            if !finding_name_ok(sp) {
                return Err(self.refuse(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &q_join(&[b"supersedes takes a finding NAME: '", sp, b"'"]),
                ));
            }
            if self.art(&u, b"knowledge").find_finding(sp).is_err() {
                return Err(self.refuse(
                    1,
                    b"ERR_ENTITY_NOT_FOUND",
                    &q_join(&[b"finding '", sp, b"' not found in unit '", &u, b"'"]),
                ));
            }
        }
        let sm = self.need(b"summary")?;
        self.nocr(b"summary", Some(&sm))?;
        let sr = self
            .pv(b"supersedes_reason")
            .unwrap_or_else(|| b"superseded".to_vec());
        self.oneline(b"supersedes_reason", &sr)?;
        let refs = self.recs_refs(b"refs")?;
        self.refs_check(&refs)?;
        let it = Item {
            kind: Some(Kind::Finding),
            name: Some(n.clone()),
            sup_name: sp,
            sup_reason: if self.pv(b"supersedes").is_some() {
                Some(sr)
            } else {
                None
            },
            summary: Some(crate::text::nb(&sm)),
            refs,
            ..Default::default()
        };
        self.add_finding(&u, &it)?;
        self.stage_art(&u, b"knowledge")?;
        self.commit()?;
        let i = self
            .art(&u, b"knowledge")
            .find_finding(&n)
            .map_err(|_| self.missing(b"finding", &n, &u))?;
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"finding\":",
            &finding_json(self.art(&u, b"knowledge"), i),
            b"}",
        ]))
    }

    pub(crate) fn f_finding_update(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let n = self.arg(0).to_vec();
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[b"knowledge".to_vec()], false, false, None, 1)?;
        self.not_closed(&u)?;
        let i = self
            .art(&u, b"knowledge")
            .find_finding(&n)
            .map_err(|_| self.missing(b"finding", &n, &u))?;
        self.nocr(
            b"summary",
            self.payload
                .get(b"summary".as_slice())
                .map(|v| v.as_slice()),
        )?;
        let refs = self.plist(b"refs")?;
        if let Some(rs) = &refs {
            for r in rs {
                self.oneline(b"refs element", r)?;
            }
        }
        {
            let k = crate::engine::key(&u, b"knowledge");
            let summary = self.pv(b"summary");
            let Some(art) = self.arts.get_mut(&k) else {
                return Err(self.refuse(
                    2,
                    b"ERR_STORAGE_WRITE",
                    b"the finding's knowledge artifact is not loaded",
                ));
            };
            if let Some(v) = summary {
                art.items[i].summary = Some(crate::text::nb(&v));
            }
            if let Some(rs) = refs {
                art.items[i].refs = rs;
            }
        }
        self.rewrite_item(&u, b"knowledge", BlockKind::Knowledge, i);
        self.stage_art(&u, b"knowledge")?;
        self.commit()?;
        let i = self
            .art(&u, b"knowledge")
            .find_finding(&n)
            .map_err(|_| self.missing(b"finding", &n, &u))?;
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"finding\":",
            &finding_json(self.art(&u, b"knowledge"), i),
            b"}",
        ]))
    }

    pub(crate) fn f_finding_supersede(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let old = self.arg(0).to_vec();
        let nw = self.arg(1).to_vec();
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[b"knowledge".to_vec()], false, false, None, 1)?;
        self.not_closed(&u)?;
        if self.art(&u, b"knowledge").find_finding(&old).is_err() {
            return Err(self.refuse(
                1,
                b"ERR_ENTITY_NOT_FOUND",
                &q_join(&[b"finding '", &old, b"' not found in unit '", &u, b"'"]),
            ));
        }
        if self.art(&u, b"knowledge").find_finding(&nw).is_ok() {
            return Err(self.refuse(
                1,
                b"ERR_ENTITY_EXISTS",
                &q_join(&[b"finding '", &nw, b"' already exists in unit '", &u, b"'"]),
            ));
        }
        let sm = self.need(b"summary")?;
        self.nocr(b"summary", Some(&sm))?;
        let sr = self.pv(b"reason").unwrap_or_else(|| b"superseded".to_vec());
        self.oneline(b"reason", &sr)?;
        let refs = self.recs_refs(b"refs")?;
        self.refs_check(&refs)?;
        let it = Item {
            kind: Some(Kind::Finding),
            name: Some(nw.clone()),
            sup_name: Some(old.clone()),
            sup_reason: Some(sr),
            summary: Some(crate::text::nb(&sm)),
            refs,
            ..Default::default()
        };
        self.add_finding(&u, &it)?;
        self.stage_art(&u, b"knowledge")?;
        self.commit()?;
        let i = self
            .art(&u, b"knowledge")
            .find_finding(&nw)
            .map_err(|_| self.missing(b"finding", &nw, &u))?;
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"superseded\":",
            &jstr(&old),
            b",\"finding\":",
            &finding_json(self.art(&u, b"knowledge"), i),
            b"}",
        ]))
    }

    pub(crate) fn f_finding_drop(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let n = self.arg(0).to_vec();
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[b"knowledge".to_vec()], false, false, None, 1)?;
        self.not_closed(&u)?;
        let i = self
            .art(&u, b"knowledge")
            .find_finding(&n)
            .map_err(|_| self.missing(b"finding", &n, &u))?;
        self.drop_item(&u, b"knowledge", BlockKind::Knowledge, i);
        self.stage_art(&u, b"knowledge")?;
        self.commit()?;
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"name\":",
            &jstr(&n),
            b"}",
        ]))
    }

    pub(crate) fn f_finding_get(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let n = self.arg(0).to_vec();
        if !finding_name_ok(&n) {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"malformed finding NAME '", &n, b"'"]),
            ));
        }
        self.fetch_unit(&u, &[b"knowledge".to_vec()], false, false, None, 1)?;
        let i = self
            .art(&u, b"knowledge")
            .find_finding(&n)
            .map_err(|_| self.missing(b"finding", &n, &u))?;
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"finding\":",
            &finding_json(self.art(&u, b"knowledge"), i),
            b"}",
        ]))
    }

    pub(crate) fn f_finding_list(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let w = self.arg(0).to_vec();
        if !matches!(w.as_slice(), b"active" | b"all") {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"finding.list takes active or all: '", &w, b"'"]),
            ));
        }
        let active = w == b"active";
        self.fetch_unit(&u, &[b"knowledge".to_vec()], false, false, None, 1)?;
        let a = self.art(&u, b"knowledge");
        let mut o = vec![b'['];
        let mut first = true;
        for it in &a.items {
            if it.kind() != Kind::Finding {
                continue;
            }
            if active && a.superseded_by.contains_key(it.name()) {
                continue;
            }
            if !first {
                o.push(b',');
            }
            first = false;
            o.extend_from_slice(&findingitem_json(a, it));
        }
        o.push(b']');
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"findings\":",
            &o,
            b"}",
        ]))
    }

    pub(crate) fn add_finding(&mut self, u: &[u8], it: &Item) -> Result<(), Fail> {
        self.append(
            u,
            b"knowledge",
            BlockKind::Knowledge,
            &item_text(it, None),
            false,
        )
    }
}
