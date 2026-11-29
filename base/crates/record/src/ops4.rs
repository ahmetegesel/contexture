//! The record's operations, part four: the referrers, the transfer, the sweep, and the
//! migration's plumbing.

use crate::model::{BlockKind, Kind};
use crate::ops::{ident_valid, Engine};
use crate::store::Fail;
use crate::model::jstr_list;
use ctx_storage::sys::path_of;
use crate::text::{jstr, q_join};

/// One refs-to row.
struct Row {
    unit: Vec<u8>,
    kind: &'static [u8],
    id: Vec<u8>,
    reference: Vec<u8>,
}

fn strip_quotes(v: &[u8]) -> Vec<u8> {
    if v.len() >= 2 && v[0] == b'"' && v[v.len() - 1] == b'"' {
        return v[1..v.len() - 1].to_vec();
    }
    v.to_vec()
}

fn want(r: &[u8], target: &[u8]) -> bool {
    if !target.contains(&b'#') {
        return r.starts_with(&q_join(&[b"unit#", target, b"/"]));
    }
    if target.starts_with(b"file#") && r.starts_with(&q_join(&[target, b"#"])) {
        return true;
    }
    r == target || r.starts_with(&q_join(&[target, b"/"]))
}

impl Engine {
    /// The REF and REFS values of one unit's stored artifacts that name the target.
    fn refs_rows(&mut self, u: &[u8], target: &[u8]) -> Result<Vec<Row>, Fail> {
        self.fetch_unit(u, &[], true, false, None, 0)?;
        let mut parts: Vec<Vec<u8>> = self.arts.keys().filter_map(|k| {
            let bar = k.iter().position(|&c| c == b'|')?;
            let (unit, part) = (&k[..bar], &k[bar + 1..]);
            (unit == u).then(|| part.to_vec())
        }).collect();
        parts.sort_by(|a, b| part_rank(a).cmp(&part_rank(b)).then_with(|| a.cmp(b)));
        let mut rows = Vec::new();
        for part in parts {
            let art = self.art(u, &part);
            let (kind, lane): (&'static [u8], Vec<u8>) = match part.as_slice() {
                b"backlog" => (b"task", Vec::new()),
                b"journal" => (b"entry", Vec::new()),
                b"knowledge" => (b"finding", Vec::new()),
                p if p.starts_with(b"lane/") => {
                    let rest = &p[5..];
                    let Some(sl) = rest.iter().position(|&c| c == b'/') else { continue };
                    let (l, a) = (&rest[..sl], &rest[sl + 1..]);
                    match a {
                        b"journal" => (b"lane_entry", l.to_vec()),
                        b"recipe" => (b"lane_recipe", l.to_vec()),
                        _ => continue,
                    }
                }
                _ => continue,
            };
            let mut id = Vec::new();
            let mut inrefs = false;
            for line in &art.lines {
                let t = line.body.as_slice();
                if kind == b"lane_recipe" {
                    if t.first().is_some_and(|&c| c != b' ' && c != b'\t') {
                        inrefs = t.starts_with(b"REFS") && t[4..].iter().all(|&c| c == b' ' || c == b'\t' || c == b':');
                        continue;
                    }
                    if t.starts_with(b"  TASKS:") || t.starts_with(b"  DECISIONS:") {
                        let v = t.iter().position(|&c| c == b':').map(|p| &t[p + 1..]).unwrap_or_default();
                        for item in v.split(|&c| c == b',').map(|x| x.trim_ascii()).filter(|x| !x.is_empty()) {
                            let w = item.split(|&c| c == b' ' || c == b'\t').next().unwrap_or_default();
                            if want(w, target) {
                                rows.push(Row { unit: u.to_vec(), kind, id: lane.clone(), reference: w.to_vec() });
                            }
                        }
                        continue;
                    }
                    if inrefs && t.first().is_some_and(|&c| c == b' ' || c == b'\t') {
                        let w = t.trim_ascii_start();
                        let w = w.split(|&c| c == b' ' || c == b'\t').next().unwrap_or_default();
                        if !w.is_empty() && want(w, target) {
                            rows.push(Row { unit: u.to_vec(), kind, id: lane.clone(), reference: w.to_vec() });
                        }
                    }
                    continue;
                }
                if t.starts_with(b"@task ") || t.starts_with(b"@entry ") || t.starts_with(b"@finding ") {
                    let mut ws = t[1..].split(|&c| c == b' ' || c == b'\t').filter(|w| !w.is_empty());
                    let _ty = ws.next().unwrap_or_default();
                    let idw = ws.next().unwrap_or_default();
                    id = if kind == b"lane_entry" { q_join(&[&lane, b"/", idw]) } else { idw.to_vec() };
                    continue;
                }
                if t.starts_with(b"  REF:") {
                    let v = strip_quotes(t[6..].trim_ascii());
                    if want(v.as_slice(), target) {
                        rows.push(Row { unit: u.to_vec(), kind, id: id.clone(), reference: v });
                    }
                    continue;
                }
                if kind == b"task" && t.starts_with(b"  REFS:") {
                    let mut v = t[7..].trim_ascii();
                    if v.first() == Some(&b'[') && v.last() == Some(&b']') && v.len() >= 2 {
                        v = &v[1..v.len() - 1];
                    }
                    for item in v.split(|&c| c == b',').map(|x| x.trim_ascii()).filter(|x| !x.is_empty()) {
                        let w = strip_quotes(item);
                        if want(w.as_slice(), target) {
                            rows.push(Row { unit: u.to_vec(), kind, id: id.clone(), reference: w });
                        }
                    }
                }
            }
        }
        Ok(rows)
    }

    pub fn f_refs_to(&mut self) -> Result<Vec<u8>, Fail> {
        let target = self.unit.clone();
        let all = self.arg(0) == b"all";
        if target.contains(&b'#') {
            // a full address
        } else if !ident_valid(&target) {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"malformed target '", &target, b"'"])));
        }
        self.fetch_all(false)?;
        let scope: Vec<Vec<u8>> = if all { self.units.clone() } else { self.active_units() };
        let mut referrers: Vec<Vec<u8>> = Vec::new();
        if !target.contains(&b'#') {
            for u in &scope {
                if self.state_of(u).ref_sessions.as_ref().is_some_and(|rs| rs.iter().any(|r| r == &target)) {
                    referrers.push(u.clone());
                }
            }
        }
        let mut rows: Vec<Row> = Vec::new();
        for u in &scope {
            rows.extend(self.refs_rows(u, &target)?);
        }
        let mut o = q_join(&[b"{\"unit\":", &jstr(&target), b",\"referrers\":["]);
        for (i, r) in referrers.iter().enumerate() {
            if i > 0 {
                o.push(b',');
            }
            o.extend_from_slice(&jstr(r));
        }
        o.extend_from_slice(b"],\"rows\":[");
        for (i, r) in rows.iter().enumerate() {
            if i > 0 {
                o.push(b',');
            }
            o.extend_from_slice(&q_join(&[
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
        o.extend_from_slice(b"]}");
        Ok(o)
    }

    pub fn f_transfer(&mut self) -> Result<Vec<u8>, Fail> {
        let dry_flag = self.unit == b"--dry-run";
        let (src, tgt, dry, extra) = if dry_flag {
            (self.arg(0).to_vec(), self.arg(1).to_vec(), true, self.args.get(2..).unwrap_or_default().to_vec())
        } else {
            (self.unit.clone(), self.arg(0).to_vec(), self.arg(1) == b"dry", self.args.get(2..).unwrap_or_default().to_vec())
        };
        if !ident_valid(&src) {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"malformed unit '", &src, b"'"])));
        }
        if !ident_valid(&tgt) {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"malformed unit '", &tgt, b"'"])));
        }
        if src == tgt {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"the source and the target are the same unit '", &src, b"'"])));
        }
        if let Some(x) = extra.first() {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"unexpected argument '", x, b"'"])));
        }
        if self.held(&src)? == false {
            return Err(self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"unit '", &src, b"' not found"])));
        }
        if self.held(&tgt)? == false {
            return Err(self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"unit '", &tgt, b"' not found"])));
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
            let i = self.art(&src, b"backlog").find_task(t).ok_or_else(|| {
                self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"task '", t, b"' not found in unit '", &src, b"'"]))
            })?;
            if self.art(&src, b"backlog").items[i].status() == b"DONE" {
                return Err(self.refuse(1, b"ERR_INVALID_TRANSITION", &q_join(&[b"task '", t, b"' is DONE; unit.transfer moves only from an open status, every status but DONE"])));
            }
            ti.push(i);
        }
        let mut fi: Vec<usize> = Vec::new();
        for f in &findings {
            let i = self.art(&src, b"knowledge").find_finding(f).ok_or_else(|| {
                self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"finding '", f, b"' not found in unit '", &src, b"'"]))
            })?;
            let it = &self.art(&src, b"knowledge").items[i];
            if it.sup_name.is_some() || self.art(&src, b"knowledge").superseded_by.contains_key(f) {
                return Err(self.refuse(1, b"ERR_INVALID_TRANSITION", &q_join(&[b"finding '", f, b"' is in a supersession chain in unit '", &src, b"'; unit.transfer moves only a finding that neither supersedes nor is superseded"])));
            }
            fi.push(i);
        }
        let mut sel_entries: Vec<usize> = Vec::new();
        for e in &entries {
            let i = self.art(&src, b"journal").last_occurrence(e).ok_or_else(|| {
                self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"entry '", e, b"' not found in unit '", &src, b"'"]))
            })?;
            if self.art(&src, b"journal").items[i].closed_by != 0 {
                return Err(self.refuse(1, b"ERR_INVALID_TRANSITION", &q_join(&[b"entry '", e, b"' is closed in unit '", &src, b"'; unit.transfer moves only open entries"])));
            }
            if self.art(&src, b"journal").items[i].occurrence > 1 {
                return Err(self.refuse(1, b"ERR_INVALID_TRANSITION", &q_join(&[b"entry '", e, b"' is a legacy duplicate in unit '", &src, b"'; unit.transfer moves only an entry whose slug the journal holds once"])));
            }
            sel_entries.push(i);
        }
        for g in &groups {
            let mut n = 0;
            for (i, it) in self.art(&src, b"journal").items.iter().enumerate() {
                if it.kind() == Kind::Entry && it.group.as_ref().is_some_and(|x| x == g) && it.closed_by == 0 {
                    if it.occurrence > 1 {
                        return Err(self.refuse(1, b"ERR_INVALID_TRANSITION", &q_join(&[b"entry '", it.slug(), b"' is a legacy duplicate in unit '", &src, b"'; unit.transfer moves only an entry whose slug the journal holds once"])));
                    }
                    sel_entries.push(i);
                    n += 1;
                }
            }
            if n == 0 {
                return Err(self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"group '", g, b"' selects no open entry in unit '", &src, b"'"])));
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
                return Err(self.refuse(1, b"ERR_ENTITY_EXISTS", &q_join(&[b"entry '", &s, b"' already exists in unit '", &tgt, b"'"])));
            }
            esl.push(s);
        }
        let mut tsl: Vec<Vec<u8>> = Vec::new();
        for i in &ti {
            let s = self.art(&src, b"backlog").items[*i].slug().to_vec();
            if self.art(&tgt, b"backlog").find_task(&s).is_some() {
                return Err(self.refuse(1, b"ERR_ENTITY_EXISTS", &q_join(&[b"task '", &s, b"' already exists in unit '", &tgt, b"'"])));
            }
            tsl.push(s);
        }
        let mut fsl: Vec<Vec<u8>> = Vec::new();
        for i in &fi {
            let s = self.art(&src, b"knowledge").items[*i].name().to_vec();
            if self.art(&tgt, b"knowledge").find_finding(&s).is_some() {
                return Err(self.refuse(1, b"ERR_ENTITY_EXISTS", &q_join(&[b"finding '", &s, b"' already exists in unit '", &tgt, b"'"])));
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
            copy.refs.push(q_join(&[b"unit#", &src, b"/entry/", &esl[j]]));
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
                self.append(&tgt, part, BlockKind::Journal, text, false);
            }
        }
        if !tsl.is_empty() {
            for (_, text) in texts.iter().filter(|(p, _)| p == b"backlog") {
                self.append(&tgt, b"backlog", BlockKind::Backlog, text, false);
            }
            for s in &tsl {
                if let Some(i) = self.art(&src, b"backlog").find_task(s) {
                    self.drop_item(&src, b"backlog", BlockKind::Backlog, i);
                }
            }
        }
        if !fsl.is_empty() {
            for (_, text) in texts.iter().filter(|(p, _)| p == b"knowledge") {
                self.append(&tgt, b"knowledge", BlockKind::Knowledge, text, false);
            }
            for s in &fsl {
                if let Some(i) = self.art(&src, b"knowledge").find_finding(s) {
                    self.drop_item(&src, b"knowledge", BlockKind::Knowledge, i);
                }
            }
        }
        let mut pairs: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        for s in &tsl {
            pairs.push((q_join(&[b"unit#", &src, b"/task/", s]), q_join(&[b"unit#", &tgt, b"/task/", s])));
        }
        for s in &fsl {
            pairs.push((q_join(&[b"unit#", &src, b"/finding/", s]), q_join(&[b"unit#", &tgt, b"/finding/", s])));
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
        let keys: Vec<Vec<u8>> = self.arts.keys().filter(|k| {
            let bar = k.iter().position(|&c| c == b'|');
            bar.is_some_and(|b| k[..b] == src || k[..b] == tgt)
        }).cloned().collect();
        let mut fwd_total = 0usize;
        for k in &keys {
            let bar = k.iter().position(|&c| c == b'|').unwrap();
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
        pointer_refs.extend(fsl.iter().map(|s| q_join(&[b"unit#", &tgt, b"/finding/", s])));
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
        let what = q_join(&[b"moved to unit ", &tgt, b": ", &crate::model::c_join(&parts, b"; ")]);
        let mut closers = Vec::new();
        if !esl.is_empty() {
            closers.push(crate::model::Closer { kind: b"CLOSES".to_vec(), targets: esl.clone(), verdict: Some(b"superseded".to_vec()), reason: Some(q_join(&[b"moved to unit ", &tgt])), xt: None, line: 0 });
        }
        let pointer = crate::model::Item { kind: Some(Kind::Entry), slug: Some(slug.clone()), anchor: Some(anchor), what: Some(what), thread: Some(b"none".to_vec()), refs: pointer_refs, closers, ..Default::default() };
        self.append(&src, b"journal", BlockKind::Journal, &crate::model::item_text(&pointer, None), false);
        changed.push(q_join(&[&src, b"|journal"]));
        // the outside rows were read before the write
        if !dry {
            let mut staged: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
            for k in &changed {
                let bar = k.iter().position(|&c| c == b'|').unwrap();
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
        let Some(v) = self.plist(k)? else { return Ok(Vec::new()) };
        let mut out = Vec::new();
        for x in v {
            let ok = if what == b"finding NAME" {
                !x.is_empty() && (x[0].is_ascii_alphanumeric() || x[0] == b'_') && x.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
            } else {
                ident_valid(&x)
            };
            if !ok {
                return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"malformed ", what, b" '", &x, b"'"])));
            }
            if !out.iter().any(|y| y == &x) {
                out.push(x);
            }
        }
        Ok(out)
    }

    fn fwd_art(&mut self, unit: &[u8], part: &[u8], pairs: &[(Vec<u8>, Vec<u8>)]) -> usize {
        let k = crate::ops::key(unit, part);
        let Some(art) = self.arts.get_mut(&k) else { return 0 };
        let block = art.block;
        let is_state = part == b"state";
        let is_doc = part.starts_with(b"lane/") && (part.ends_with(b"/recipe") || part.ends_with(b"/report"));
        let mut n = 0;
        for line in &mut art.lines {
            let s = line.body.clone();
            if s.first() == Some(&b'@') || s.first() == Some(&b'#') {
                continue;
            }
            if is_state && (s.starts_with(b"ref_sessions") || s.starts_with(b"repos") || s.starts_with(b"status") || s.starts_with(b"current_anchor")) {
                continue;
            }
            if !is_state && !is_doc && (s.starts_with(b"  NOTE:") || s.starts_with(b"  CLOSES:") || s.starts_with(b"  SUPERSEDES:")) {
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


    pub fn f_sweep(&mut self) -> Result<Vec<u8>, Fail> {
        let mut argv = vec![self.unit.clone()];
        argv.extend(self.args.clone());
        let mut dry = false;
        let mut del = false;
        let mut i = 0;
        while i < argv.len() {
            match argv[i].as_slice() {
                b"--dry-run" if dry => return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"--dry-run is given twice")),
                b"--dry-run" => {
                    dry = true;
                    i += 1;
                }
                b"--delete" if del => return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"--delete is given twice")),
                b"--delete" => {
                    del = true;
                    i += 1;
                }
                _ => break,
            }
        }
        let rest: Vec<Vec<u8>> = argv[i..].to_vec();
        if rest.is_empty() {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"unit.sweep takes the units or --all"));
        }
        // the declaration guard: the installed unit data declares the state unsearched
        let decl = self.store.data_reader(&self.store.ns.clone(), b"--with-unsearched").map_err(|f| {
            let msg = first_line_msg(&f.stderr);
            Fail { rc: 2, stderr: q_join(&[self.label(), b": error: ", &msg, b"\n"]) }
        })?;
        if !decl.split(|&c| c == b'\n').any(|l| {
            l.starts_with(b"@unsearched\t") && {
                let u = &l[12..];
                u.ends_with(b">/state") && u.starts_with(b"<") && u[1..u.len() - 7].iter().all(|&c| c.is_ascii_alphanumeric() || c == b'_')
            }
        }) {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                b"the installed unit declaration does not declare the state unsearched, so the sweep would take every unit's state for a key outside the document rules; it swept nothing (install the whole unit module first)",
            ));
        }
        let sw_dir = match std::env::var_os("SW_DIR") {
            Some(v) => ctx_storage::sys::os_bytes(&v),
            None => self.work.scratch()?,
        };
        if !ctx_storage::sys::is_dir(&sw_dir) || !ctx_storage::sys::writable(&sw_dir) {
            return Err(self.refuse(2, b"ERR_STORAGE_WRITE", b"cannot write the sweep folder"));
        }
        let run_file = q_join(&[&sw_dir, b"/run"]);
        let stop_file = q_join(&[&sw_dir, b"/stop"]);
        let _ = std::fs::remove_file(ctx_storage::sys::path_of(&run_file));
        let _ = std::fs::remove_file(ctx_storage::sys::path_of(&stop_file));
        let mut calls = 0usize;
        let mut segments: Vec<(Vec<u8>, Vec<u8>)> = Vec::new(); // kind, name
        let all = rest.first().map(|a| a.as_slice()) == Some(b"--all");
        if all {
            let keys = self.store.list(b"").map_err(|f| self.store_fail(f, b"store.list", b"the storage layer list failed (ERR_STORAGE_READ)"))?;
            let mut seen: Vec<Vec<u8>> = Vec::new();
            for k in keys {
                let Some(sl) = k.iter().position(|&c| c == b'/') else { continue };
                let seg = k[..sl].to_vec();
                if !seen.iter().any(|x| x == &seg) {
                    seen.push(seg);
                }
            }
            let mut units: Vec<Vec<u8>> = Vec::new();
            for k in self.store.list(b"").map_err(|f| self.store_fail(f, b"store.list", b"the storage layer list failed (ERR_STORAGE_READ)"))? {
                if let Some(u) = k.strip_suffix(b"/state") {
                    if !u.contains(&b'/') {
                        units.push(u.to_vec());
                    }
                }
            }
            for seg in seen {
                let kind = if units.iter().any(|u| u == &seg) { b"unit".to_vec() } else { b"prefix".to_vec() };
                segments.push((kind, seg));
            }
        } else {
            for u in &rest {
                if !ident_valid(u) {
                    return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"malformed unit '", u, b"'"])));
                }
                if !self.held(u)? {
                    return Err(self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"unit '", u, b"' not found"])));
                }
                segments.push((b"unit".to_vec(), u.clone()));
            }
        }
        let stamp = if dry || del { String::new() } else { format!("{}-{}", String::from_utf8_lossy(&ctx_storage::sys::local_time("%Y%m%d-%H%M%S")).to_string(), std::process::id()) };
        let _ = std::fs::write(ctx_storage::sys::path_of(&run_file), format!("{stamp}\n"));
        let _ = std::fs::write(ctx_storage::sys::path_of(&q_join(&[&sw_dir, b"/sweep.tsv"])), b"");
        let mut fallback_asked = false;
        let mut fallback_walked = false;
        let mut tsv = Vec::new();
        for (kind, seg) in &segments {
            calls += 1;
            let what = if kind == b"unit" { q_join(&[b"unit '", seg, b"'"]) } else { q_join(&[b"key segment '", seg, b"' outside the units"]) };
            if !dry {
                self.lock_unit(seg)?;
            }
            let mut guard_file: Option<Vec<u8>> = None;
            if dry {
                let mut dargs: Vec<Vec<u8>> = vec![b"--dry-run".to_vec()];
                if del {
                    dargs.push(b"--delete".to_vec());
                }
                dargs.push(q_join(&[b"--prefix=", seg, b"/"]));
                let drefs: Vec<&[u8]> = dargs.iter().map(|a| a.as_slice()).collect();
                let ans = self.sweep_call(&sw_dir, calls, &what, &drefs)?;
                if let Some(n) = self.sweep_shadowed(&ans, &what, seg)? {
                    if n > 0 {
                        let w = if n == 1 { "1 key".to_string() } else { format!("{n} keys") };
                        return Err(self.refuse(
                            1,
                            b"ERR_ENTITY_EXISTS",
                            &q_join(&[&what, b": key prefix '", seg, b"/' is held in both roots of namespace '", &self.store.ns.clone(), b"', so the sweep would take the deprecated root's copy of ", w.as_bytes(), b" the root holds too; it swept nothing of it (ctx unit migrate refuses it too)"]),
                        ));
                    }
                }
                guard_file = Some(ans);
            } else if !fallback_asked || fallback_walked {
                fallback_asked = true;
                let ans = self.sweep_call(&sw_dir, calls + 100000, &what, &[b"--dry-run".as_slice(), &q_join(&[b"--prefix=", seg, b"/"])])?;
                if let Some(n) = self.sweep_shadowed(&ans, &what, seg)? {
                    if n > 0 {
                        let w = if n == 1 { "1 key".to_string() } else { format!("{n} keys") };
                        return Err(self.refuse(
                            1,
                            b"ERR_ENTITY_EXISTS",
                            &q_join(&[&what, b": key prefix '", seg, b"/' is held in both roots of namespace '", &self.store.ns.clone(), b"', so the sweep would take the deprecated root's copy of ", w.as_bytes(), b" the root holds too; it swept nothing of it (ctx unit migrate refuses it too)"]),
                        ));
                    }
                    fallback_walked = true;
                } else {
                    fallback_walked = false;
                }
            }
            if !dry {
                let mut args: Vec<Vec<u8>> = Vec::new();
                if del {
                    args.push(b"--delete".to_vec());
                }
                if !stamp.is_empty() {
                    args.push(q_join(&[b"--stamp=", stamp.as_bytes()]));
                }
                args.push(q_join(&[b"--prefix=", seg, b"/"]));
                let refs: Vec<&[u8]> = args.iter().map(|a| a.as_slice()).collect();
                let ans = self.sweep_call(&sw_dir, calls, &what, &refs)?;
                let _ = ans;
                self.work.unlock_all();
            } else {
                let _ = guard_file;
            }
            let line = q_join(&[kind, b"\t", seg, b"\t", format!("{calls}.json").as_bytes(), b"\n"]);
            tsv.extend_from_slice(&line);
            let _ = std::fs::OpenOptions::new().append(true).open(path_of(&q_join(&[&sw_dir, b"/sweep.tsv"]))).and_then(|mut f| std::io::Write::write_all(&mut f, &line));
        }
        if all {
            calls += 1;
            let mut targs: Vec<Vec<u8>> = Vec::new();
            if dry {
                targs.push(b"--dry-run".to_vec());
                if del {
                    targs.push(b"--delete".to_vec());
                }
            } else {
                if del {
                    targs.push(b"--delete".to_vec());
                }
                if !stamp.is_empty() {
                    targs.push(q_join(&[b"--stamp=", stamp.as_bytes()]));
                }
            }
            targs.push(b"--loose".to_vec());
            let refs: Vec<&[u8]> = targs.iter().map(|a| a.as_slice()).collect();
            self.sweep_call(&sw_dir, calls, b"the top of the roots", &refs)?;
            let line = q_join(&[b"top\t-\t", format!("{calls}.json").as_bytes(), b"\n"]);
            tsv.extend_from_slice(&line);
            let _ = std::fs::OpenOptions::new().append(true).open(path_of(&q_join(&[&sw_dir, b"/sweep.tsv"]))).and_then(|mut f| std::io::Write::write_all(&mut f, &line));
        }
        let _ = std::fs::write(ctx_storage::sys::path_of(&q_join(&[&sw_dir, b"/sweep.tsv"])), &tsv);
        let mode = if del { "delete" } else { "move" };
        Ok(q_join(&[b"{\"mode\":\"", mode.as_bytes(), b"\",\"dry_run\":", if dry { b"true" } else { b"false" }, b",\"calls\":", calls.to_string().as_bytes(), b"}"]))
    }

    /// One storage layer sweep call, its answer kept as <dir>/<n>.json; a refusal writes the
    /// stop file with the items it swept before and becomes the function's one line.
    fn sweep_call(&mut self, dir: &[u8], n: usize, what: &[u8], args: &[&[u8]]) -> Result<Vec<u8>, Fail> {
        match self.store.sweep(args) {
            Ok(ans) => {
                let f = q_join(&[dir, b"/", n.to_string().as_bytes(), b".json"]);
                let _ = std::fs::write(ctx_storage::sys::path_of(&f), &ans);
                Ok(ans)
            }
            Err(f) => {
                let msg = first_line_msg(&f.stderr);
                let done = msg
                    .windows(b"items swept before it".len())
                    .position(|w| w == b"items swept before it")
                    .map(|p| {
                        let b = &msg[..p];
                        let digits: Vec<u8> = b.iter().rev().skip_while(|c| **c == b' ').take_while(|c| c.is_ascii_digit()).copied().collect();
                        let s: String = digits.iter().rev().map(|&c| c as char).collect();
                        if s.is_empty() { "0".to_string() } else { s }
                    })
                    .unwrap_or_else(|| "0".to_string());
                let _ = std::fs::write(ctx_storage::sys::path_of(&q_join(&[dir, b"/stop"])), format!("{done}\n"));
                Err(Fail { rc: f.rc, stderr: q_join(&[self.label(), b": error: ", what, b": ", &msg, b"\n"]) })
            }
        }
    }

    /// The both-roots guard of one segment from its dry run answer: Some(count) when the
    /// fallback was walked, None when it was not.
    fn sweep_shadowed(&self, ans: &[u8], _what: &[u8], _seg: &[u8]) -> Result<Option<usize>, Fail> {
        const START: &[u8] = b"\"fallback\":{\"state\":\"";
        let Some(p) = find_bytes(ans, START) else { return Ok(None) };
        let s = &ans[p + START.len()..];
        let Some(q) = s.iter().position(|&c| c == b'"') else { return Ok(None) };
        if &s[..q] != b"walked" {
            return Ok(None);
        }
        const KEY: &[u8] = b"\"shadowed_keys\":{\"count\":";
        let rest = &s[q..];
        let Some(k) = find_bytes(rest, KEY) else { return Ok(Some(0)) };
        let n = &rest[k + KEY.len()..];
        let len = n.iter().take_while(|c| c.is_ascii_digit()).count();
        Ok(Some(String::from_utf8_lossy(&n[..len]).parse().unwrap_or(0)))
    }

}

fn part_rank(p: &[u8]) -> u8 {
    match p {
        b"state" => 0,
        b"backlog" => 1,
        b"journal" => 2,
        b"knowledge" => 3,
        _ => 4,
    }
}

fn find_bytes(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    (0..=hay.len() - needle.len()).find(|&i| &hay[i..i + needle.len()] == needle)
}

/// The first stderr line, its "<function>: error: " prefix stripped when it carries one.
pub(crate) fn first_line_msg(stderr: &[u8]) -> Vec<u8> {
    let first = stderr.split(|&c| c == b'\n').next().unwrap_or_default();
    if let Some(p) = find_bytes(first, b": error: ") {
        return first[p + 9..].to_vec();
    }
    first.to_vec()
}

pub(crate) fn _keep2() {}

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
