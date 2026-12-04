//! The transfer: the open tasks, findings, and entries one unit moves to another in one batch.

use ctx_storage::flags;

use crate::engine::{ident_valid, Engine};
use crate::model::jstr_list;
use crate::model::{BlockKind, Kind};
use crate::store::Fail;
use crate::text::{jstr, q_join};

impl Engine {
    /// Move open tasks, findings, and entries from one unit to another in one batch.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when a selector, a status or a read refuses, or the commit fails.
    pub fn f_transfer(&mut self) -> Result<Vec<u8>, Fail> {
        let dry_flag = matches!(
            flags::classify(&self.unit),
            flags::Kind::Flag {
                name: b"dry-run",
                value: None
            }
        );
        let (src, tgt, dry, extra) = if dry_flag {
            (
                self.arg(0).to_vec(),
                self.arg(1).to_vec(),
                true,
                self.args.get(2..).unwrap_or_default().to_vec(),
            )
        } else {
            (
                self.unit.clone(),
                self.arg(0).to_vec(),
                self.arg(1) == b"dry",
                self.args.get(2..).unwrap_or_default().to_vec(),
            )
        };
        if !ident_valid(&src) {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"malformed unit '", &src, b"'"]),
            ));
        }
        if !ident_valid(&tgt) {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"malformed unit '", &tgt, b"'"]),
            ));
        }
        if src == tgt {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"the source and the target are the same unit '", &src, b"'"]),
            ));
        }
        if let Some(x) = extra.first() {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"unexpected argument '", x, b"'"]),
            ));
        }
        if !self.held(&src)? {
            return Err(self.refuse(
                1,
                b"ERR_ENTITY_NOT_FOUND",
                &q_join(&[b"unit '", &src, b"' not found"]),
            ));
        }
        if !self.held(&tgt)? {
            return Err(self.refuse(
                1,
                b"ERR_ENTITY_NOT_FOUND",
                &q_join(&[b"unit '", &tgt, b"' not found"]),
            ));
        }
        if !dry {
            let first = if src < tgt { src.clone() } else { tgt.clone() };
            let second = if src < tgt { tgt.clone() } else { src.clone() };
            self.lock_unit(&first)?;
            self.lock_unit(&second)?;
        }
        self.fetch_unit(&src, &[], true, false, None, 1)?;
        self.fetch_unit(&tgt, &[], true, false, None, 1)?;
        self.not_closed(&src)?;
        self.not_closed(&tgt)?;
        self.want_anchor_named(&src)?;
        self.want_anchor_named(&tgt)?;
        let tasks = self.sel_list(b"tasks", b"task slug")?;
        let findings = self.sel_list(b"findings", b"finding NAME")?;
        let entries = self.sel_list(b"entries", b"entry slug")?;
        let groups = self.sel_list(b"groups", b"group")?;
        if tasks.is_empty() && findings.is_empty() && entries.is_empty() && groups.is_empty() {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"unit.transfer takes at least one selector: a task, a finding, an entry, or a group"));
        }
        let d = self.need(b"date")?;
        let ep = self.need(b"epoch")?;
        if !crate::model::is_date(&d) {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"date takes YYYY-MM-DD"));
        }
        if ep.is_empty() || !ep.iter().all(u8::is_ascii_digit) {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"epoch takes digits"));
        }
        let mut ti: Vec<usize> = Vec::new();
        for t in &tasks {
            let i = self
                .art(&src, b"backlog")
                .find_task(t)
                .map_err(|_| self.missing(b"task", t, &src))?;
            if self.art(&src, b"backlog").items[i].status() == b"DONE" {
                return Err(self.refuse(1, b"ERR_INVALID_TRANSITION", &q_join(&[b"task '", t, b"' is DONE; unit.transfer moves only from an open status, every status but DONE"])));
            }
            ti.push(i);
        }
        let mut fi: Vec<usize> = Vec::new();
        for f in &findings {
            let i = self
                .art(&src, b"knowledge")
                .find_finding(f)
                .map_err(|_| self.missing(b"finding", f, &src))?;
            let it = &self.art(&src, b"knowledge").items[i];
            if it.sup_name.is_some() || self.art(&src, b"knowledge").superseded_by.contains_key(f) {
                return Err(self.refuse(1, b"ERR_INVALID_TRANSITION", &q_join(&[b"finding '", f, b"' is in a supersession chain in unit '", &src, b"'; unit.transfer moves only a finding that neither supersedes nor is superseded"])));
            }
            fi.push(i);
        }
        let mut sel_entries: Vec<usize> = Vec::new();
        for e in &entries {
            let i = self
                .art(&src, b"journal")
                .last_occurrence(e)
                .ok_or_else(|| {
                    self.refuse(
                        1,
                        b"ERR_ENTITY_NOT_FOUND",
                        &q_join(&[b"entry '", e, b"' not found in unit '", &src, b"'"]),
                    )
                })?;
            if self.art(&src, b"journal").items[i].closed_by != 0 {
                return Err(self.refuse(
                    1,
                    b"ERR_INVALID_TRANSITION",
                    &q_join(&[
                        b"entry '",
                        e,
                        b"' is closed in unit '",
                        &src,
                        b"'; unit.transfer moves only open entries",
                    ]),
                ));
            }
            if self.art(&src, b"journal").items[i].occurrence > 1 {
                return Err(self.refuse(
                    1,
                    b"ERR_INVALID_TRANSITION",
                    &q_join(&[
                        b"entry '",
                        e,
                        b"' is a legacy duplicate in unit '",
                        &src,
                        b"'; unit.transfer moves only an entry whose slug the journal holds once",
                    ]),
                ));
            }
            sel_entries.push(i);
        }
        for g in &groups {
            let mut n = 0;
            for (i, it) in self.art(&src, b"journal").items.iter().enumerate() {
                if it.kind() == Kind::Entry
                    && it.group.as_ref().is_some_and(|x| x == g)
                    && it.closed_by == 0
                {
                    if it.occurrence > 1 {
                        return Err(self.refuse(1, b"ERR_INVALID_TRANSITION", &q_join(&[b"entry '", it.slug(), b"' is a legacy duplicate in unit '", &src, b"'; unit.transfer moves only an entry whose slug the journal holds once"])));
                    }
                    sel_entries.push(i);
                    n += 1;
                }
            }
            if n == 0 {
                return Err(self.refuse(
                    1,
                    b"ERR_ENTITY_NOT_FOUND",
                    &q_join(&[
                        b"group '",
                        g,
                        b"' selects no open entry in unit '",
                        &src,
                        b"'",
                    ]),
                ));
            }
        }
        sel_entries.sort();
        sel_entries.dedup();
        ti.sort();
        fi.sort();
        let mut esl: Vec<Vec<u8>> = Vec::new();
        for i in &sel_entries {
            let s = self.art(&src, b"journal").items[*i].slug().to_vec();
            if self.art(&tgt, b"journal").held(&s).is_some() {
                return Err(self.refuse(
                    1,
                    b"ERR_ENTITY_EXISTS",
                    &q_join(&[b"entry '", &s, b"' already exists in unit '", &tgt, b"'"]),
                ));
            }
            esl.push(s);
        }
        let mut tsl: Vec<Vec<u8>> = Vec::new();
        for i in &ti {
            let s = self.art(&src, b"backlog").items[*i].slug().to_vec();
            if self.art(&tgt, b"backlog").find_task(&s).is_ok() {
                return Err(self.refuse(
                    1,
                    b"ERR_ENTITY_EXISTS",
                    &q_join(&[b"task '", &s, b"' already exists in unit '", &tgt, b"'"]),
                ));
            }
            tsl.push(s);
        }
        let mut fsl: Vec<Vec<u8>> = Vec::new();
        for i in &fi {
            let s = self.art(&src, b"knowledge").items[*i].name().to_vec();
            if self.art(&tgt, b"knowledge").find_finding(&s).is_ok() {
                return Err(self.refuse(
                    1,
                    b"ERR_ENTITY_EXISTS",
                    &q_join(&[b"finding '", &s, b"' already exists in unit '", &tgt, b"'"]),
                ));
            }
            fsl.push(s);
        }
        let mut outside: Vec<Vec<u8>> = Vec::new();
        let mut moved_refs: Vec<Vec<u8>> = Vec::new();
        for s in &tsl {
            moved_refs.push(q_join(&[b"unit#", &src, b"/task/", s]));
        }
        for s in &fsl {
            moved_refs.push(q_join(&[b"unit#", &src, b"/finding/", s]));
        }
        self.fetch_all(false)?;
        for u in self.active_units() {
            if u == src || u == tgt {
                continue;
            }
            for r in self.refs_rows(&u, &src)? {
                if !moved_refs.iter().any(|m| m == &r.reference) {
                    continue;
                }
                outside.push(q_join(&[
                    b"{\"unit\":",
                    &jstr(&r.unit),
                    b",\"kind\":",
                    &jstr(r.kind),
                    b",\"id\":",
                    &jstr(&r.id),
                    b",\"ref\":",
                    &jstr(&r.reference),
                    b"}",
                ]));
            }
        }
        let tanchor = self.state_of(&tgt).anchor.clone();
        let mut texts: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        for (j, i) in sel_entries.iter().enumerate() {
            let it = &self.art(&src, b"journal").items[*i];
            let mut copy = it.clone();
            copy.anchor = Some(tanchor.clone());
            copy.closers.clear();
            copy.refs
                .push(q_join(&[b"unit#", &src, b"/entry/", &esl[j]]));
            texts.push((b"journal".to_vec(), crate::model::item_text(&copy, None)));
        }
        for (j, i) in ti.iter().enumerate() {
            let it = &self.art(&src, b"backlog").items[*i];
            let _ = j;
            texts.push((b"backlog".to_vec(), crate::model::item_lines(it)));
        }
        for (j, i) in fi.iter().enumerate() {
            let it = &self.art(&src, b"knowledge").items[*i];
            let _ = j;
            texts.push((b"knowledge".to_vec(), crate::model::item_lines(it)));
        }
        if !esl.is_empty() {
            for (part, text) in texts.iter().filter(|(p, _)| p == b"journal") {
                self.append(&tgt, part, BlockKind::Journal, text, false)?;
            }
        }
        if !tsl.is_empty() {
            for (_, text) in texts.iter().filter(|(p, _)| p == b"backlog") {
                self.append(&tgt, b"backlog", BlockKind::Backlog, text, false)?;
            }
            for s in &tsl {
                if let Ok(i) = self.art(&src, b"backlog").find_task(s) {
                    self.drop_item(&src, b"backlog", BlockKind::Backlog, i);
                }
            }
        }
        if !fsl.is_empty() {
            for (_, text) in texts.iter().filter(|(p, _)| p == b"knowledge") {
                self.append(&tgt, b"knowledge", BlockKind::Knowledge, text, false)?;
            }
            for s in &fsl {
                if let Ok(i) = self.art(&src, b"knowledge").find_finding(s) {
                    self.drop_item(&src, b"knowledge", BlockKind::Knowledge, i);
                }
            }
        }
        let mut pairs: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        for s in &tsl {
            pairs.push((
                q_join(&[b"unit#", &src, b"/task/", s]),
                q_join(&[b"unit#", &tgt, b"/task/", s]),
            ));
        }
        for s in &fsl {
            pairs.push((
                q_join(&[b"unit#", &src, b"/finding/", s]),
                q_join(&[b"unit#", &tgt, b"/finding/", s]),
            ));
        }
        let mut changed: Vec<Vec<u8>> = Vec::new();
        if !esl.is_empty() {
            changed.push(q_join(&[&tgt, b"|journal"]));
        }
        if !tsl.is_empty() {
            changed.push(q_join(&[&tgt, b"|backlog"]));
            changed.push(q_join(&[&src, b"|backlog"]));
        }
        if !fsl.is_empty() {
            changed.push(q_join(&[&tgt, b"|knowledge"]));
            changed.push(q_join(&[&src, b"|knowledge"]));
        }
        let keys: Vec<Vec<u8>> = self
            .arts
            .keys()
            .filter(|k| {
                let bar = k.iter().position(|&c| c == b'|');
                bar.is_some_and(|b| k[..b] == src || k[..b] == tgt)
            })
            .cloned()
            .collect();
        let mut fwd_total = 0usize;
        for k in &keys {
            let Some(bar) = k.iter().position(|&c| c == b'|') else {
                return Err(self.refuse(
                    2,
                    b"ERR_STORAGE_CORRUPT",
                    b"a changed artifact key carries no unit separator",
                ));
            };
            let unit = k[..bar].to_vec();
            let part = k[bar + 1..].to_vec();
            let c = self.fwd_art(&unit, &part, &pairs);
            if c > 0 {
                fwd_total += c;
                changed.push(k.clone());
            }
        }
        let mut pointer_refs: Vec<Vec<u8>> = Vec::new();
        pointer_refs.extend(esl.iter().map(|s| q_join(&[b"unit#", &tgt, b"/entry/", s])));
        pointer_refs.extend(tsl.iter().map(|s| q_join(&[b"unit#", &tgt, b"/task/", s])));
        pointer_refs.extend(
            fsl.iter()
                .map(|s| q_join(&[b"unit#", &tgt, b"/finding/", s])),
        );
        let anchor = self.state_of(&src).anchor;
        let slug = self.gen_slug(&src, b"journal", &q_join(&[&d, b"-event-", &ep]));
        let mut parts: Vec<Vec<u8>> = Vec::new();
        if !tsl.is_empty() {
            parts.push(q_join(&[b"tasks ", &crate::model::c_join(&tsl, b", ")]));
        }
        if !fsl.is_empty() {
            parts.push(q_join(&[b"findings ", &crate::model::c_join(&fsl, b", ")]));
        }
        if !esl.is_empty() {
            parts.push(q_join(&[b"entries ", &crate::model::c_join(&esl, b", ")]));
        }
        let what = q_join(&[
            b"moved to unit ",
            &tgt,
            b": ",
            &crate::model::c_join(&parts, b"; "),
        ]);
        let mut closers = Vec::new();
        if !esl.is_empty() {
            closers.push(crate::model::Closer {
                kind: b"CLOSES".to_vec(),
                targets: esl.clone(),
                verdict: Some(b"superseded".to_vec()),
                reason: Some(q_join(&[b"moved to unit ", &tgt])),
                xt: None,
                line: 0,
            });
        }
        let pointer = crate::model::Item {
            kind: Some(Kind::Entry),
            slug: Some(slug.clone()),
            anchor: Some(anchor),
            what: Some(what),
            thread: Some(b"none".to_vec()),
            refs: pointer_refs,
            closers,
            ..Default::default()
        };
        self.append(
            &src,
            b"journal",
            BlockKind::Journal,
            &crate::model::item_text(&pointer, None),
            false,
        )?;
        changed.push(q_join(&[&src, b"|journal"]));
        // the outside rows were read before the write
        if !dry {
            let mut staged: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
            for k in &changed {
                let Some(bar) = k.iter().position(|&c| c == b'|') else {
                    return Err(self.refuse(
                        2,
                        b"ERR_STORAGE_CORRUPT",
                        b"a changed artifact key carries no unit separator",
                    ));
                };
                let (unit, part) = (k[..bar].to_vec(), k[bar + 1..].to_vec());
                if !staged.iter().any(|(a, b)| a == &unit && b == &part) {
                    staged.push((unit, part));
                }
            }
            for (unit, part) in staged {
                self.stage_art(&unit, &part)?;
            }
            self.commit()?;
        }
        let outside_json = q_join(&[b"[", &outside.join(&b','), b"]"]);
        let tasks_json = q_join(&[b"[", &jstr_list(&tsl), b"]"]);
        let findings_json = q_join(&[b"[", &jstr_list(&fsl), b"]"]);
        let entries_json = q_join(&[b"[", &jstr_list(&esl), b"]"]);
        Ok(q_join(&[
            b"{\"source\":",
            &jstr(&src),
            b",\"target\":",
            &jstr(&tgt),
            b",\"dry_run\":",
            if dry { b"true" } else { b"false" },
            b",\"tasks\":",
            &tasks_json,
            b",\"findings\":",
            &findings_json,
            b",\"entries\":",
            &entries_json,
            b",\"pointer\":",
            &jstr(&slug),
            b",\"forwarded\":",
            fwd_total.to_string().as_bytes(),
            b",\"outside\":",
            &outside_json,
            b"}",
        ]))
    }

    fn sel_list(&self, k: &[u8], what: &[u8]) -> Result<Vec<Vec<u8>>, Fail> {
        let Some(v) = self.plist(k)? else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for x in v {
            let ok = if what == b"finding NAME" {
                !x.is_empty()
                    && (x[0].is_ascii_alphanumeric() || x[0] == b'_')
                    && x.iter()
                        .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
            } else {
                ident_valid(&x)
            };
            if !ok {
                return Err(self.refuse(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &q_join(&[b"malformed ", what, b" '", &x, b"'"]),
                ));
            }
            if !out.iter().any(|y| y == &x) {
                out.push(x);
            }
        }
        Ok(out)
    }

    fn fwd_art(&mut self, unit: &[u8], part: &[u8], pairs: &[(Vec<u8>, Vec<u8>)]) -> usize {
        let k = crate::engine::key(unit, part);
        let Some(art) = self.arts.get_mut(&k) else {
            return 0;
        };
        let block = art.block;
        let is_state = part == b"state";
        let is_doc = part.starts_with(b"lane/")
            && (part.ends_with(b"/recipe") || part.ends_with(b"/report"));
        let mut n = 0;
        for line in &mut art.lines {
            let s = line.body.clone();
            if s.first() == Some(&b'@') || s.first() == Some(&b'#') {
                continue;
            }
            if is_state
                && (s.starts_with(b"ref_sessions")
                    || s.starts_with(b"repos")
                    || s.starts_with(b"status")
                    || s.starts_with(b"current_anchor"))
            {
                continue;
            }
            if !is_state
                && !is_doc
                && (s.starts_with(b"  NOTE:")
                    || s.starts_with(b"  CLOSES:")
                    || s.starts_with(b"  SUPERSEDES:"))
            {
                continue;
            }
            let (t, c) = fwd_line(&s, pairs);
            if c > 0 {
                line.body = t;
                n += c;
            }
        }
        if n > 0 {
            let bytes = art.bytes();
            self.put_art(unit, part, block, &bytes);
        }
        n
    }
}

fn is_slug(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'-'
}

fn is_addr(c: u8) -> bool {
    is_slug(c) || c == b'.' || c == b'#' || c == b'/'
}

/// fwd_line: every exact moved address written as its target address; an occurrence counts
/// when no address character stands before it and no slug character after it, a trailing
/// period cut only when no slug character follows it.
fn fwd_line(s: &[u8], pairs: &[(Vec<u8>, Vec<u8>)]) -> (Vec<u8>, usize) {
    let mut out = s.to_vec();
    let mut count = 0;
    for (old, new) in pairs {
        if old.is_empty() || !out.windows(old.len()).any(|w| w == old.as_slice()) {
            continue;
        }
        let mut o = Vec::with_capacity(out.len());
        let mut pos = 0;
        while let Some(p) = find_at(&out, old, pos) {
            let before = if p > 0 { out[p - 1] } else { 0 };
            let next = out.get(p + old.len()).copied();
            let after = out.get(p + old.len() + 1).copied();
            let mut hit = before == 0 || !is_addr(before);
            if hit {
                hit = match next {
                    None => true,
                    Some(b'.') => after.is_none_or(|c| !is_slug(c)),
                    Some(c) => !is_addr(c),
                };
            }
            o.extend_from_slice(&out[pos..p]);
            if hit {
                o.extend_from_slice(new);
                count += 1;
            } else {
                o.extend_from_slice(old);
            }
            pos = p + old.len();
        }
        o.extend_from_slice(&out[pos..]);
        out = o;
    }
    (out, count)
}

fn find_at(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    (from..=hay.len() - needle.len()).find(|&i| &hay[i..i + needle.len()] == needle)
}
