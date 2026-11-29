//! The record's operations, part three: findings, lanes, search, and the audit.

use crate::model::{
    entry_json, finding_json, findingitem_json, item_text, jstr_list, laneentry_json, next_kind, BlockKind, Item, Kind,
};
use crate::ops::{ident_valid, Engine};
use crate::store::Fail;
use crate::model::is_date_slug;
use crate::text::{jbool, jstr, jstr_opt, q_join};

fn finding_name_ok(s: &[u8]) -> bool {
    !s.is_empty() && s[0].is_ascii_alphanumeric() && s.iter().all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-'))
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
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"malformed finding NAME '", &n, b"'"])));
        }
        if self.art(&u, b"knowledge").find_finding(&n).is_some() {
            return Err(self.refuse(1, b"ERR_ENTITY_EXISTS", &q_join(&[b"finding '", &n, b"' already exists in unit '", &u, b"'"])));
        }
        let sp = self.pv(b"supersedes").filter(|v| !v.is_empty());
        if let Some(sp) = &sp {
            self.oneline(b"supersedes", sp)?;
            if !finding_name_ok(sp) {
                return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"supersedes takes a finding NAME: '", sp, b"'"])));
            }
            if self.art(&u, b"knowledge").find_finding(sp).is_none() {
                return Err(self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"finding '", sp, b"' not found in unit '", &u, b"'"])));
            }
        }
        let sm = self.need(b"summary")?;
        self.nocr(b"summary", Some(&sm))?;
        let sr = self.pv(b"supersedes_reason").unwrap_or_else(|| b"superseded".to_vec());
        self.oneline(b"supersedes_reason", &sr)?;
        let refs = self.recs_refs(b"refs")?;
        self.refs_check(&refs)?;
        let it = Item { kind: Some(Kind::Finding), name: Some(n.clone()), sup_name: sp, sup_reason: if self.pv(b"supersedes").is_some() { Some(sr) } else { None }, summary: Some(crate::text::nb(&sm)), refs, ..Default::default() };
        self.add_finding(&u, &it);
        self.stage_art(&u, b"knowledge")?;
        self.commit()?;
        let i = self.art(&u, b"knowledge").find_finding(&n).unwrap();
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"finding\":", &finding_json(self.art(&u, b"knowledge"), i), b"}"]))
    }

    pub(crate) fn f_finding_update(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let n = self.arg(0).to_vec();
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[b"knowledge".to_vec()], false, false, None, 1)?;
        self.not_closed(&u)?;
        let i = self.art(&u, b"knowledge").find_finding(&n).ok_or_else(|| self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"finding '", &n, b"' not found in unit '", &u, b"'"])))?;
        self.nocr(b"summary", self.payload.get(&b"summary".to_vec()).map(|v| v.as_slice()))?;
        let refs = self.plist(b"refs")?;
        if let Some(rs) = &refs {
            for r in rs {
                self.oneline(b"refs element", r)?;
            }
        }
        {
            let k = crate::ops::key(&u, b"knowledge");
            let summary = self.pv(b"summary");
            let art = self.arts.get_mut(&k).unwrap();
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
        let i = self.art(&u, b"knowledge").find_finding(&n).unwrap();
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"finding\":", &finding_json(self.art(&u, b"knowledge"), i), b"}"]))
    }

    pub(crate) fn f_finding_supersede(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let old = self.arg(0).to_vec();
        let nw = self.arg(1).to_vec();
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[b"knowledge".to_vec()], false, false, None, 1)?;
        self.not_closed(&u)?;
        if self.art(&u, b"knowledge").find_finding(&old).is_none() {
            return Err(self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"finding '", &old, b"' not found in unit '", &u, b"'"])));
        }
        if self.art(&u, b"knowledge").find_finding(&nw).is_some() {
            return Err(self.refuse(1, b"ERR_ENTITY_EXISTS", &q_join(&[b"finding '", &nw, b"' already exists in unit '", &u, b"'"])));
        }
        let sm = self.need(b"summary")?;
        self.nocr(b"summary", Some(&sm))?;
        let sr = self.pv(b"reason").unwrap_or_else(|| b"superseded".to_vec());
        self.oneline(b"reason", &sr)?;
        let refs = self.recs_refs(b"refs")?;
        self.refs_check(&refs)?;
        let it = Item { kind: Some(Kind::Finding), name: Some(nw.clone()), sup_name: Some(old.clone()), sup_reason: Some(sr), summary: Some(crate::text::nb(&sm)), refs, ..Default::default() };
        self.add_finding(&u, &it);
        self.stage_art(&u, b"knowledge")?;
        self.commit()?;
        let i = self.art(&u, b"knowledge").find_finding(&nw).unwrap();
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"superseded\":", &jstr(&old), b",\"finding\":", &finding_json(self.art(&u, b"knowledge"), i), b"}"]))
    }

    pub(crate) fn f_finding_drop(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let n = self.arg(0).to_vec();
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[b"knowledge".to_vec()], false, false, None, 1)?;
        self.not_closed(&u)?;
        let i = self.art(&u, b"knowledge").find_finding(&n).ok_or_else(|| self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"finding '", &n, b"' not found in unit '", &u, b"'"])))?;
        self.drop_item(&u, b"knowledge", BlockKind::Knowledge, i);
        self.stage_art(&u, b"knowledge")?;
        self.commit()?;
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"name\":", &jstr(&n), b"}"]))
    }

    pub(crate) fn f_finding_get(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let n = self.arg(0).to_vec();
        if !finding_name_ok(&n) {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"malformed finding NAME '", &n, b"'"])));
        }
        self.fetch_unit(&u, &[b"knowledge".to_vec()], false, false, None, 1)?;
        let i = self.art(&u, b"knowledge").find_finding(&n).ok_or_else(|| self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"finding '", &n, b"' not found in unit '", &u, b"'"])))?;
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"finding\":", &finding_json(self.art(&u, b"knowledge"), i), b"}"]))
    }

    pub(crate) fn f_finding_list(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let active = self.arg(0) == b"active";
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
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"findings\":", &o, b"}"]))
    }

    // ---- lanes ----
    pub(crate) fn lane_needed(&self, u: &[u8], l: &[u8]) -> Result<(), Fail> {
        if self.lanes.iter().any(|(x, y)| x == u && y == l) {
            Ok(())
        } else {
            Err(self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"lane '", l, b"' not found in unit '", u, b"'"])))
        }
    }

    pub(crate) fn f_lane_create(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let l = self.arg(0).to_vec();
        let replace = self.arg(1) == b"replace";
        if !ident_valid(&l) {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"malformed lane '", &l, b"'"])));
        }
        if self.args.len() > 2 {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"unexpected argument '", &self.args[2], b"'"])));
        }
        if self.args.len() == 2 && !replace {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"lane.create takes the mode replace: '", &self.args[1], b"'"])));
        }
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[], false, false, None, 1)?;
        if replace {
            self.fetch_unit(&u, &[], false, false, Some(&l), 1)?;
        } else {
            self.fetch_unit(&u, &[], false, true, None, 1)?;
        }
        self.not_closed(&u)?;
        let doc = self.doc.clone();
        self.recipe_refs_check(&doc)?;
        if replace {
            self.lane_needed(&u, &l)?;
            let k = self.art(&u, &q_join(&[b"lane/", &l, b"/journal"]));
            if !k.items.is_empty() || k.preamble.as_ref().is_some_and(|p| !p.is_empty()) {
                return Err(self.refuse(1, b"ERR_INVALID_TRANSITION", &q_join(&[b"lane '", &l, b"' is started; lane.create replace moves only from an unstarted lane; a started lane takes a new lane"])));
            }
            self.stage_doc(&q_join(&[b"lanes/", &l, b"/recipe.md"]), &doc)?;
            self.commit()?;
            return Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"lane\":", &jstr(&l), b"}"]));
        }
        if self.lanes.iter().any(|(x, y)| x == &u && y == &l) {
            return Err(self.refuse(1, b"ERR_ENTITY_EXISTS", &q_join(&[b"lane '", &l, b"' already exists in unit '", &u, b"'"])));
        }
        self.stage_doc(&q_join(&[b"lanes/", &l, b"/recipe.md"]), &doc)?;
        self.put_art(&u, &q_join(&[b"lane/", &l, b"/journal"]), Some(BlockKind::LaneJournal), b"");
        self.stage_art(&u, &q_join(&[b"lane/", &l, b"/journal"]))?;
        self.commit()?;
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"lane\":", &jstr(&l), b"}"]))
    }

    pub(crate) fn f_lane_record(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let l = self.arg(0).to_vec();
        if !ident_valid(&l) {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"malformed lane '", &l, b"'"])));
        }
        if self.args.len() > 1 {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"unexpected argument '", &self.args[1], b"'"])));
        }
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[], false, false, Some(&l), 1)?;
        self.not_closed(&u)?;
        self.lane_needed(&u, &l)?;
        let part = q_join(&[b"lane/", &l, b"/journal"]);
        let slug = match self.pv(b"slug") {
            Some(s) => {
                self.oneline(b"slug", &s)?;
                if !ident_valid(&s) {
                    return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"malformed slug '", &s, b"'"])));
                }
                if self.art(&u, &part).held(&s).is_some() {
                    return Err(self.refuse(1, b"ERR_ENTITY_EXISTS", &q_join(&[b"lane entry '", &l, b"/", &s, b"' already exists in unit '", &u, b"'"])));
                }
                s
            }
            None => Vec::new(),
        };
        let what = self.need(b"what")?;
        self.oneline(b"what", &what)?;
        let th = self.pv(b"thread");
        self.oneline(b"thread", th.as_deref().unwrap_or_default())?;
        let refs = self.recs_refs(b"refs")?;
        self.refs_check(&refs)?;
        let slug = if slug.is_empty() {
            let d = self.need(b"date")?;
            let ep = self.need(b"epoch")?;
            if !crate::model::is_date(&d) {
                return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"date takes YYYY-MM-DD"));
            }
            if ep.is_empty() || !ep.iter().all(u8::is_ascii_digit) {
                return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"epoch takes digits"));
            }
            self.gen_slug(&u, &part, &q_join(&[&d, b"-event-", &ep]))
        } else {
            slug
        };
        let it = Item { kind: Some(Kind::Entry), slug: Some(slug), what: Some(what), thread: th, refs, ..Default::default() };
        self.append(&u, &part, BlockKind::LaneJournal, &item_text(&it, None), false);
        self.stage_art(&u, &part)?;
        self.commit()?;
        let i = self.art(&u, &part).items.len() - 1;
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"lane\":", &jstr(&l), b",\"entry\":", &laneentry_json(self.art(&u, &part), i, &l), b"}"]))
    }

    pub(crate) fn f_lane_write_report(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let l = self.arg(0).to_vec();
        if !ident_valid(&l) {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"malformed lane '", &l, b"'"])));
        }
        if self.args.len() > 1 {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"unexpected argument '", &self.args[1], b"'"])));
        }
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[], false, true, None, 1)?;
        self.not_closed(&u)?;
        self.lane_needed(&u, &l)?;
        let doc = self.doc.clone();
        self.stage_doc(&q_join(&[b"lanes/", &l, b"/report.md"]), &doc)?;
        self.commit()?;
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"lane\":", &jstr(&l), b",\"bytes\":", self.doc_size.to_string().as_bytes(), b"}"]))
    }

    pub(crate) fn f_lane_get(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let l = self.arg(0).to_vec();
        let a = self.arg(1).to_vec();
        if !ident_valid(&l) {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"malformed lane '", &l, b"'"])));
        }
        if !matches!(a.as_slice(), b"recipe" | b"report" | b"journal") {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"lane.get takes recipe, journal, or report: '", &a, b"'"])));
        }
        if self.args.len() > 2 {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"unexpected argument '", &self.args[2], b"'"])));
        }
        self.fetch_unit(&u, &[], false, false, Some(&l), 1)?;
        self.lane_needed(&u, &l)?;
        let part = q_join(&[b"lane/", &l, b"/", &a]);
        if a == b"journal" {
            let j = self.art(&u, &part);
            let mut o = q_join(&[b"{\"unit\":", &jstr(&u), b",\"lane\":", &jstr(&l), b",\"artifact\":\"journal\",\"preamble\":", &jstr_opt(j.preamble.as_deref()), b",\"items\":["]);
            for (i, it) in j.items.iter().enumerate() {
                if i > 0 {
                    o.push(b',');
                }
                if it.kind() == Kind::Anchor {
                    o.extend_from_slice(&crate::model::anchor_json(j, i));
                } else {
                    o.extend_from_slice(&laneentry_json(j, i, &l));
                }
            }
            o.extend_from_slice(b"]}");
            return Ok(o);
        }
        let j = self.art(&u, &part);
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"lane\":", &jstr(&l), b",\"artifact\":", &jstr(&a), b",\"content\":", &crate::model::doc_json(j), b"}"]))
    }

    // ---- search ----
    // ---- audit ----
    pub(crate) fn f_session_audit_impl(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        self.fetch_unit(&u, &[b"backlog".to_vec(), b"journal".to_vec()], false, false, None, 1)?;
        if !self.art(&u, b"journal").present {
            return Err(self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"artifact 'journal' not found in unit '", &u, b"'"])));
        }
        Ok(audit_json(&u, self.art(&u, b"backlog"), self.art(&u, b"journal")))
    }
}

fn ascii_lower(s: &[u8]) -> Vec<u8> {
    s.iter().map(|c| c.to_ascii_lowercase()).collect()
}

fn contains_ci(hay: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    if hay.len() < needle.len() {
        return false;
    }
    for i in 0..=hay.len() - needle.len() {
        if hay[i..i + needle.len()].iter().map(|c| c.to_ascii_lowercase()).eq(needle.iter().copied()) {
            return true;
        }
    }
    false
}

/// af: one audit finding.
struct Af {
    code: &'static [u8],
    severity: &'static [u8],
    slug: Option<Vec<u8>>,
    line: Option<usize>,
    detail: Option<Vec<u8>>,
    first_line: Option<usize>,
    occurrence: Option<usize>,
}

pub fn audit_json(u: &[u8], kb: &crate::model::Art, kj: &crate::model::Art) -> Vec<u8> {
    let mut afs: Vec<Af> = Vec::new();
    let mut dirty = false;
    // group 1: the raw journal lines
    let mut seen: std::collections::HashMap<Vec<u8>, (usize, usize)> = std::collections::HashMap::new();
    let mut owner: Option<Vec<u8>> = None;
    for (i, l) in kj.lines.iter().enumerate() {
        let head = l.body.as_slice();
        let line = i + 1;
        if let Some(rest) = head.strip_prefix(b"@entry ") {
            let mut ws = rest.trim_ascii_start().split(|&c| c == b' ' || c == b'\t');
            let s = ws.next().unwrap_or_default().to_vec();
            owner = Some(s.clone());
            let e = seen.entry(s.clone()).or_insert((line, 0));
            e.1 += 1;
            if e.0 != line {
                afs.push(Af { code: b"LEGACY_DUPLICATE_SLUG", severity: b"warning", slug: Some(s.clone()), line: Some(line), detail: None, first_line: Some(e.0), occurrence: Some(e.1) });
            }
            if !is_date_slug(&s) {
                afs.push(Af { code: b"DATELESS_SLUG", severity: b"error", slug: Some(s.clone()), line: Some(line), detail: None, first_line: None, occurrence: None });
                dirty = true;
            }
            if head.windows(8).any(|w| w == b"[(THREAD" || false) {
                // the inline marker check below
            }
            if inline_marker(head) {
                afs.push(Af { code: b"INLINE_MARKER", severity: b"error", slug: Some(s), line: Some(line), detail: None, first_line: None, occurrence: None });
                dirty = true;
            }
            continue;
        }
        if head.starts_with(b"  [") && bracketed_field(head) {
            afs.push(Af { code: b"BRACKETED_FIELD", severity: b"error", slug: owner.clone(), line: Some(line), detail: Some(head[2..].to_vec()), first_line: None, occurrence: None });
            dirty = true;
        }
        let mut ws = head.split(|&c| c == b' ' || c == b'\t');
        let w = ws.find(|x| !x.is_empty()).unwrap_or_default();
        if w == b"CLOSES:" || w == b"SUPERSEDES:" {
            let mut val = head;
            if let Some(p) = find_marker(val) {
                val = &val[p..];
            }
            let mut end = val.len();
            if let Some(p) = val.windows(3).position(|w| w == b" - ") {
                end = end.min(p);
            }
            if let Some(p) = val.windows(2).position(|w| w == b" (") {
                end = end.min(p);
            }
            let val = &val[..end];
            if !val.split(|&c| c == b' ' || c == b'\t').any(is_date_slug) {
                afs.push(Af { code: b"SLUGLESS_CLOSER", severity: b"error", slug: owner.clone(), line: Some(line), detail: None, first_line: None, occurrence: None });
                dirty = true;
            }
        }
    }
    // group 2
    let mut prior: std::collections::HashSet<Vec<u8>> = std::collections::HashSet::new();
    let mut seen2: std::collections::HashSet<Vec<u8>> = std::collections::HashSet::new();
    for it in &kj.items {
        if it.kind() != Kind::Entry {
            continue;
        }
        for c in &it.closers {
            for t in &c.targets {
                if !prior.contains(t) && !seen2.contains(t) {
                    seen2.insert(t.clone());
                    afs.push(Af { code: b"DANGLING_CLOSER", severity: b"error", slug: Some(it.slug().to_vec()), line: Some(c.line), detail: Some(t.clone()), first_line: None, occurrence: None });
                    dirty = true;
                }
            }
        }
        prior.insert(it.slug().to_vec());
    }
    for it in &kj.items {
        if it.kind() == Kind::Entry && it.know && it.closed_by == 0 {
            afs.push(Af { code: b"UNHARVESTED_KNOWLEDGE", severity: b"error", slug: Some(it.slug().to_vec()), line: Some(it.head_line), detail: None, first_line: None, occurrence: None });
            dirty = true;
        }
    }
    let mut donewhats: Vec<Vec<u8>> = Vec::new();
    for it in &kj.items {
        if it.kind() != Kind::Entry {
            continue;
        }
        if let Some(w) = &it.what {
            donewhats.push(w.clone());
        }
        for (k, v) in &it.extra_fields {
            if k == b"WHAT" {
                donewhats.push(v.clone());
            }
        }
    }
    for it in &kb.items {
        if it.kind() != Kind::Task || it.status() != b"DONE" {
            continue;
        }
        let needle = q_join(&[b"backlog/", it.slug(), b": DONE"]);
        if !donewhats.iter().any(|w| contains(w, &needle)) {
            afs.push(Af { code: b"DONE_WITHOUT_EVENT", severity: b"error", slug: Some(it.slug().to_vec()), line: None, detail: None, first_line: None, occurrence: None });
            dirty = true;
        }
    }
    for it in &kj.items {
        if it.kind() != Kind::Entry {
            continue;
        }
        let s = it.slug();
        if is_date_slug(s) && s[..10].to_vec().as_slice() >= b"2026-09-18" && it.thread.is_none() {
            afs.push(Af { code: b"MISSING_THREAD", severity: b"error", slug: Some(s.to_vec()), line: Some(it.head_line), detail: None, first_line: None, occurrence: None });
            dirty = true;
        }
    }
    let mut o = q_join(&[b"{\"unit\":", &jstr(u), b",\"clean\":", jbool(!dirty), b",\"findings\":["]);
    for (i, a) in afs.iter().enumerate() {
        if i > 0 {
            o.push(b',');
        }
        o.extend_from_slice(&q_join(&[
            b"{\"code\":",
            &jstr(a.code),
            b",\"severity\":",
            &jstr(a.severity),
            b",\"slug\":",
            &jstr_opt(a.slug.as_deref()),
            b",\"line\":",
            a.line.map(|n| n.to_string()).unwrap_or_else(|| "null".into()).as_bytes(),
            b",\"detail\":",
            &jstr_opt(a.detail.as_deref()),
            b",\"first_line\":",
            a.first_line.map(|n| n.to_string()).unwrap_or_else(|| "null".into()).as_bytes(),
            b",\"occurrence\":",
            a.occurrence.map(|n| n.to_string()).unwrap_or_else(|| "null".into()).as_bytes(),
            b"}",
        ]));
    }
    o.extend_from_slice(b"],\"open_threads\":[");
    let mut first = true;
    for it in &kj.items {
        if it.kind() != Kind::Entry || it.closed_by != 0 {
            continue;
        }
        let Some(t) = it.thread.as_deref().filter(|t| *t != b"none") else { continue };
        if !first {
            o.push(b',');
        }
        first = false;
        o.extend_from_slice(&q_join(&[b"{\"slug\":", &jstr(it.slug()), b",\"thread\":", &jstr(t), b",\"line\":", it.tline.to_string().as_bytes(), b"}"]));
    }
    o.extend_from_slice(b"]}");
    o
}

fn inline_marker(head: &[u8]) -> bool {
    [&b"[THREAD:"[..], b"[KNOWLEDGE:", b"[RHYTHM:"].iter().any(|m| head.windows(m.len()).any(|w| w == *m))
}

fn bracketed_field(head: &[u8]) -> bool {
    for k in [&b"THREAD"[..], b"KNOWLEDGE", b"GROUP", b"RHYTHM", b"REF", b"CLOSES", b"SUPERSEDES"] {
        if head.starts_with(b"  [") && head[3..].starts_with(k) && head.get(3 + k.len()) == Some(&b':') {
            return true;
        }
    }
    false
}

fn find_marker(v: &[u8]) -> Option<usize> {
    for marker in [&b"CLOSES:"[..], b"SUPERSEDES:"] {
        if let Some(p) = v.windows(marker.len()).position(|w| w == marker) {
            let mut q = p + marker.len();
            while q < v.len() && (v[q] == b' ' || v[q] == b'\t') {
                q += 1;
            }
            return Some(q);
        }
    }
    None
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    hay.windows(needle.len()).any(|w| w == needle)
}
