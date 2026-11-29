//! The record's operations, part two: the session, task, entry, finding, lane, and search
//! functions.

use crate::model::{
    anchor_json, backlog_json, board_json, entry_json, entryitem_json, item_text, jstr_list, knowledge_json, laneentry_json, last_event,
    next_kind, state_json, task_json, taskitem_json, Art, BlockKind, Item, Kind, State,
};
use crate::ops::{ident_valid, Engine};
use crate::ops3::audit_json;
use crate::store::Fail;
use crate::model::{is_date, is_date_slug};
use crate::text::{jbool, jstr, q_join};

fn words(s: &[u8]) -> Vec<Vec<u8>> {
    s.split(|&c| c == b' ' || c == b'\t' || c == b'\n').filter(|w| !w.is_empty()).map(|w| w.to_vec()).collect()
}

fn kind_block(kind: BlockKind) -> Option<BlockKind> {
    Some(kind)
}

impl Engine {
    pub fn dispatch(&mut self) -> Result<Vec<u8>, Fail> {
        let f = self.fn_name.clone();
        match f.as_slice() {
            b"session.create" => self.f_session_create(),
            b"session.list" => self.f_session_list(),
            b"session.active" => self.f_session_active(),
            b"state.refs" => self.f_state_refs(),
            b"session.load" => self.f_session_load(),
            b"session.refload" => self.f_session_refload(),
            b"session.board" => self.f_session_board(),
            b"session.audit" => self.f_session_audit(),
            b"session.stamp" => self.f_session_stamp(),
            b"session.objective" => self.f_session_objective(),
            b"session.refs" => self.f_session_refs(),
            b"session.close" => self.f_session_close(),
            b"session.reopen" => self.f_session_reopen(),
            b"session.units" => self.f_session_units(),
            b"task.add" => self.f_task_add(),
            b"task.update" => self.f_task_update(),
            b"task.start" => self.f_task_start(),
            b"task.complete" => self.f_task_complete(),
            b"task.reopen" => self.f_task_reopen(),
            b"task.drop" => self.f_task_drop(),
            b"task.list" => self.f_task_list(),
            b"task.get" => self.f_task_get(),
            b"entry.record" => self.f_entry_record(),
            b"entry.get" => self.f_entry_get(),
            b"entry.list" => self.f_entry_list(),
            b"entry.closure" => self.f_entry_closure(),
            b"finding.add" => self.f_finding_add(),
            b"finding.update" => self.f_finding_update(),
            b"finding.supersede" => self.f_finding_supersede(),
            b"finding.drop" => self.f_finding_drop(),
            b"finding.get" => self.f_finding_get(),
            b"finding.list" => self.f_finding_list(),
            b"lane.create" => self.f_lane_create(),
            b"lane.record" => self.f_lane_record(),
            b"lane.write_report" => self.f_lane_write_report(),
            b"lane.get" => self.f_lane_get(),
            b"search.query" => crate::search::run(self),
            b"session.refs_to" => self.f_refs_to(),
            b"unit.transfer" => self.f_transfer(),
            b"unit.migrate" => self.f_migrate(),
            b"unit.sweep" => self.f_sweep(),
            _ => Err(self.refuse(2, b"ERR_CAPABILITY_UNSUPPORTED", &q_join(&[b"unknown function '", &f, b"'"]))),
        }
    }

    // ---- session ----
    pub(crate) fn f_session_create(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        if !ident_valid(&u) {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"malformed unit '", &u, b"'"])));
        }
        let ob = self.need(b"objective")?;
        let att = self.need(b"attention")?;
        self.oneline(b"objective", &ob)?;
        self.oneline(b"attention", &att)?;
        let repos = self.recs_refs(b"repos")?;
        self.lock_unit(&u)?;
        let keys = self.store.list(&q_join(&[&u, b"/"])).map_err(|f| self.store_fail(f, b"store.list", b"the storage layer list failed (ERR_STORAGE_READ)"))?;
        if !keys.is_empty() {
            return Err(self.refuse(1, b"ERR_ENTITY_EXISTS", &q_join(&[b"unit '", &u, b"' already exists"])));
        }
        let st = State { status: b"ACTIVE".to_vec(), anchor: b"A1".to_vec(), has_anchor_line: true, objective: ob, repos, ..State::default() };
        self.put_art(&u, b"state", None, &st.text());
        self.put_art(&u, b"backlog", Some(BlockKind::Backlog), b"");
        self.put_art(&u, b"knowledge", Some(BlockKind::Knowledge), b"");
        let anchor = Item { kind: Some(Kind::Anchor), anchor: Some(b"A1".to_vec()), cont: Some(b"A0".to_vec()), att: Some(att), ..Default::default() };
        self.put_art(&u, b"journal", Some(BlockKind::Journal), &item_text(&anchor, None));
        self.stage_art(&u, b"state")?;
        self.stage_art(&u, b"backlog")?;
        self.stage_art(&u, b"knowledge")?;
        self.stage_art(&u, b"journal")?;
        self.commit()?;
        let mut o = b"{\"unit\":".to_vec();
        o.extend_from_slice(&jstr(&u));
        o.extend_from_slice(b",\"state\":");
        o.extend_from_slice(&state_json(&u, &self.state_of(&u)));
        o.push(b'}');
        Ok(o)
    }

    pub(crate) fn f_session_list(&mut self) -> Result<Vec<u8>, Fail> {
        self.fetch_all(true)?;
        let mut o = b"{\"store\":".to_vec();
        o.extend_from_slice(if self.units.is_empty() { b"\"absent\"".as_slice() } else { b"\"present\"".as_slice() });
        o.extend_from_slice(b",\"units\":[");
        let units = self.units.clone();
        for (i, u) in units.iter().enumerate() {
            if i > 0 {
                o.push(b',');
            }
            let mut j = state_json(u, &self.state_of(u));
            j.pop();
            o.extend_from_slice(&j);
            o.extend_from_slice(b",\"last_event\":");
            o.extend_from_slice(&crate::text::jstr_opt(last_event(self.art(u, b"journal")).as_deref()));
            o.push(b'}');
        }
        o.extend_from_slice(b"]}");
        Ok(o)
    }

    pub(crate) fn active_listing(&self, u: &[u8], aa: bool) -> Vec<u8> {
        let mut j = state_json(u, &self.state_of(u));
        j.pop();
        if !aa {
            j.extend_from_slice(b",\"next_task\":null,\"task_count\":null,\"backlog_present\":null}");
            return j;
        }
        let kb = self.art(u, b"backlog");
        let mut nt: Option<(Vec<u8>, Vec<u8>)> = None;
        for it in &kb.items {
            if it.kind() == Kind::Task && it.status() == b"IN_PROGRESS" {
                nt = Some((it.slug().to_vec(), it.status().to_vec()));
                break;
            }
        }
        if nt.is_none() {
            for it in &kb.items {
                if it.kind() == Kind::Task && it.status() != b"DONE" {
                    nt = Some((it.slug().to_vec(), it.status().to_vec()));
                    break;
                }
            }
        }
        let count = kb.items.iter().filter(|it| it.kind() == Kind::Task).count();
        j.extend_from_slice(b",\"next_task\":");
        match nt {
            Some((s, st)) => j.extend_from_slice(&q_join(&[b"{\"slug\":", &jstr(&s), b",\"status\":", &jstr(&st), b"}"])),
            None => j.extend_from_slice(b"null"),
        }
        j.extend_from_slice(&q_join(&[b",\"task_count\":", count.to_string().as_bytes(), b",\"backlog_present\":", jbool(kb.preamble.is_some())]));
        j.push(b'}');
        j
    }

    pub(crate) fn f_session_active(&mut self) -> Result<Vec<u8>, Fail> {
        let named = if self.unit.is_empty() { None } else { Some(self.unit.clone()) };
        if !self.args.is_empty() {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"unexpected argument '", &self.args[0], b"'"])));
        }
        if let Some(u) = &named {
            if !ident_valid(u) {
                return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"malformed unit '", u, b"'"])));
            }
            let have = self.fetch_unit(u, &[], false, false, None, 0)?;
            let _ = have;
            if self.units.iter().any(|x| x == u) && self.state_of(u).active() {
                self.fetch_exact(u, &[b"backlog".to_vec()])?;
            }
        } else {
            self.fetch_all(false)?;
            let active = self.active_units();
            for u in active {
                self.fetch_exact(&u, &[b"backlog".to_vec()])?;
            }
        }
        let units = self.units.clone();
        let mut o = b"{\"store\":".to_vec();
        o.extend_from_slice(if units.is_empty() { b"\"absent\"".as_slice() } else { b"\"present\"".as_slice() });
        o.extend_from_slice(b",\"units\":[");
        for (i, u) in units.iter().enumerate() {
            if i > 0 {
                o.push(b',');
            }
            let aa = self.state_of(u).active();
            o.extend_from_slice(&self.active_listing(u, aa));
        }
        o.extend_from_slice(b"]}");
        Ok(o)
    }

    pub(crate) fn f_state_refs(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        self.fetch_unit(&u, &[], false, false, None, 0)?;
        let mut o = Vec::new();
        for r in self.state_refs_list(&u) {
            o.extend_from_slice(&r);
            o.push(b'\n');
        }
        Ok(o)
    }

    pub(crate) fn refload_out(&self, u: &[u8]) -> Vec<u8> {
        if !self.units.iter().any(|x| x == u) {
            return q_join(&[b"{\"unit\":", &jstr(u), b",\"present\":false,\"knowledge\":null,\"board\":null}"]);
        }
        let mut o = q_join(&[b"{\"unit\":", &jstr(u), b",\"present\":true,\"knowledge\":"]);
        o.extend_from_slice(&knowledge_json(self.art(u, b"knowledge")));
        o.extend_from_slice(b",\"board\":");
        let j = self.art(u, b"journal");
        if j.preamble.is_none() {
            o.extend_from_slice(b"null");
        } else {
            o.extend_from_slice(&board_json(u, self.art(u, b"backlog"), j, false));
        }
        o.push(b'}');
        o
    }

    pub(crate) fn f_session_load(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let parts: Vec<Vec<u8>> = Vec::new();
        self.fetch_unit(&u, &parts, false, false, None, 1)?;
        let refs = self.state_refs_list(&u);
        self.fetch_exact(&u, &[b"backlog".to_vec(), b"knowledge".to_vec(), b"journal".to_vec()])?;
        for r in &refs {
            if !ident_valid(r) || r == &u {
                continue;
            }
            if self.held(r)? {
                self.fetch_unit(r, &[b"backlog".to_vec(), b"knowledge".to_vec(), b"journal".to_vec()], false, false, None, 0)?;
            }
        }
        let mut o = q_join(&[b"{\"unit\":", &jstr(&u), b",\"state\":"]);
        o.extend_from_slice(&state_json(&u, &self.state_of(&u)));
        o.extend_from_slice(b",\"backlog\":");
        o.extend_from_slice(&backlog_json(self.art(&u, b"backlog")));
        o.extend_from_slice(b",\"knowledge\":");
        o.extend_from_slice(&knowledge_json(self.art(&u, b"knowledge")));
        o.extend_from_slice(b",\"board\":");
        let j = self.art(&u, b"journal");
        if j.preamble.is_none() {
            o.extend_from_slice(b"null");
        } else {
            o.extend_from_slice(&board_json(&u, self.art(&u, b"backlog"), j, false));
        }
        o.extend_from_slice(b",\"refs\":[");
        for (i, r) in refs.iter().enumerate() {
            if i > 0 {
                o.push(b',');
            }
            o.extend_from_slice(&self.refload_out(r));
        }
        o.extend_from_slice(b"]}");
        Ok(o)
    }

    pub(crate) fn f_session_refload(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let mut all = vec![u.clone()];
        all.extend(self.args.iter().cloned());
        for r in &all {
            if !ident_valid(r) {
                return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"malformed unit '", r, b"'"])));
            }
            if !self.held(r)? {
                return Err(self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"unit '", r, b"' not found"])));
            }
        }
        for r in &all {
            self.fetch_unit(r, &[b"backlog".to_vec(), b"knowledge".to_vec(), b"journal".to_vec()], false, false, None, 0)?;
        }
        let mut o = b"{\"refs\":[".to_vec();
        for (i, r) in all.iter().enumerate() {
            if i > 0 {
                o.push(b',');
            }
            o.extend_from_slice(&self.refload_out(r));
        }
        o.extend_from_slice(b"]}");
        Ok(o)
    }

    pub(crate) fn fetch_journal_unit(&mut self, u: &[u8]) -> Result<(), Fail> {
        self.fetch_unit(u, &[b"backlog".to_vec(), b"journal".to_vec()], false, false, None, 1)?;
        if !self.art(u, b"journal").present {
            return Err(self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"artifact 'journal' not found in unit '", u, b"'"])));
        }
        Ok(())
    }

    pub(crate) fn f_session_board(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        self.fetch_journal_unit(&u)?;
        Ok(board_json(&u, self.art(&u, b"backlog"), self.art(&u, b"journal"), true))
    }

    pub(crate) fn f_session_audit(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        self.fetch_journal_unit(&u)?;
        Ok(audit_json(&u, self.art(&u, b"backlog"), self.art(&u, b"journal")))
    }

    pub(crate) fn f_session_stamp(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[b"journal".to_vec()], false, false, None, 1)?;
        self.not_closed(&u)?;
        let dt = self.need(b"date")?;
        if !is_date(&dt) {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"date takes YYYY-MM-DD"));
        }
        let mut st = self.state_of(&u);
        if !st.anchor.starts_with(b"A") || !st.anchor[1..].iter().all(u8::is_ascii_digit) || !st.has_anchor_line {
            return Err(self.refuse(2, b"ERR_STORAGE_CORRUPT", &q_join(&[b"the state's current_anchor '", &st.anchor, b"' is not A<N>"])));
        }
        let old = st.anchor.clone();
        let n = format!("A{}", String::from_utf8_lossy(&st.anchor[1..]).parse::<u64>().unwrap_or(0) + 1);
        st.anchor = n.clone().into_bytes();
        self.st_write(&u, &st);
        let anchor = Item { kind: Some(Kind::Anchor), anchor: Some(n.clone().into_bytes()), adate: Some(dt), ..Default::default() };
        self.append(&u, b"journal", BlockKind::Journal, &item_text(&anchor, None), true);
        self.stage_art(&u, b"state")?;
        self.stage_art(&u, b"journal")?;
        self.commit()?;
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"previous_anchor\":",
            &jstr(&old),
            b",\"current_anchor\":",
            &jstr(&n.into_bytes()),
            b",\"receipt\":",
            &anchor_json(self.art(&u, b"journal"), self.art(&u, b"journal").items.len() - 1),
            b"}",
        ]))
    }

    pub(crate) fn f_session_objective(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[b"journal".to_vec()], false, false, None, 1)?;
        self.not_closed(&u)?;
        let ob = self.need(b"objective")?;
        self.oneline(b"objective", &ob)?;
        let dt = self.need(b"date")?;
        if !is_date(&dt) {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"date takes YYYY-MM-DD"));
        }
        let mut st = self.state_of(&u);
        let old = st.objective.clone();
        if ob == old {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"the objective is unchanged"));
        }
        st.objective = ob.clone();
        self.st_write(&u, &st);
        let what = q_join(&[b"objective reworded from \"", &old, b"\" to \"", &ob, b"\""]);
        let r = self.receipt(&u, &what, &q_join(&[&dt, b"-objective"]))?;
        self.stage_art(&u, b"state")?;
        self.stage_art(&u, b"journal")?;
        self.commit()?;
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"previous_objective\":",
            &jstr(&old),
            b",\"objective\":",
            &jstr(&ob),
            b",\"receipt\":",
            &entry_json(self.art(&u, b"journal"), r - 1, false),
            b"}",
        ]))
    }

    pub(crate) fn f_session_refs(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        self.lock_unit(&u)?;
        self.fetch_all(false)?;
        self.not_closed(&u)?;
        let mut v = Vec::new();
        for a in &self.args {
            if !self.units.iter().any(|x| x == a) {
                return Err(self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"unit '", a, b"' not found"])));
            }
            v.push(a.clone());
        }
        let mut st = self.state_of(&u);
        st.ref_sessions = Some(v.clone());
        self.st_write(&u, &st);
        self.stage_art(&u, b"state")?;
        self.commit()?;
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"ref_sessions\":[", &jstr_list(&v), b"]}"]))
    }

    pub(crate) fn f_session_close(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        self.lock_unit(&u)?;
        self.fetch_journal_unit(&u)?;
        let mut st = self.state_of(&u);
        if st.status != b"ACTIVE" {
            return Err(self.refuse(1, b"ERR_INVALID_TRANSITION", &q_join(&[b"unit '", &u, b"' is ", &st.status, b"; session.close moves only from ACTIVE"])));
        }
        st.status = b"CLOSED".to_vec();
        self.st_write(&u, &st);
        self.stage_art(&u, b"state")?;
        self.commit()?;
        let kb = self.art(&u, b"backlog");
        let open: Vec<Vec<u8>> = kb.items.iter().filter(|it| it.kind() == Kind::Task && it.status() != b"DONE").map(|it| it.slug().to_vec()).collect();
        let audit = audit_json(&u, kb, self.art(&u, b"journal"));
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"status\":\"CLOSED\",\"open_tasks\":[", &jstr_list(&open), b"],\"audit\":", &audit, b"}"]))
    }

    pub(crate) fn f_session_reopen(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[], false, false, None, 1)?;
        let mut st = self.state_of(&u);
        if st.status != b"CLOSED" {
            return Err(self.refuse(1, b"ERR_INVALID_TRANSITION", &q_join(&[b"unit '", &u, b"' is ", &st.status, b"; session.reopen moves only from CLOSED"])));
        }
        st.status = b"ACTIVE".to_vec();
        self.st_write(&u, &st);
        self.stage_art(&u, b"state")?;
        self.commit()?;
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"status\":\"ACTIVE\"}"]))
    }

    pub(crate) fn f_session_units(&mut self) -> Result<Vec<u8>, Fail> {
        let repo = self.unit.clone();
        if repo.is_empty() || !repo.iter().all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-' | b'/')) {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"malformed repo '", &repo, b"'"])));
        }
        self.fetch_all(false)?;
        let mut known: Vec<Vec<u8>> = Vec::new();
        let mut out = Vec::new();
        let units = self.units.clone();
        for u in &units {
            let st = self.state_of(u);
            let mut hit = false;
            for r in &st.repos {
                if r == &repo {
                    hit = true;
                }
                if !known.iter().any(|k| k == r) {
                    known.push(r.clone());
                }
            }
            if hit {
                if !out.is_empty() {
                    out.push(b',');
                }
                out.extend_from_slice(&state_json(u, &st));
            }
        }
        known.sort();
        Ok(q_join(&[b"{\"repo\":", &jstr(&repo), b",\"units\":[", &out, b"],\"known_repos\":[", &jstr_list(&known), b"]}"]))
    }

    // ---- tasks ----
    pub(crate) fn f_task_add(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let s = self.arg(0).to_vec();
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[b"backlog".to_vec()], false, false, None, 1)?;
        self.not_closed(&u)?;
        if self.art(&u, b"backlog").find_task(&s).is_some() {
            return Err(self.refuse(1, b"ERR_ENTITY_EXISTS", &q_join(&[b"task '", &s, b"' already exists in unit '", &u, b"'"])));
        }
        let ob = self.need(b"objective")?;
        self.oneline(b"objective", &ob)?;
        let desc = self.pv(b"desc").map(|v| crate::text::nb(&v));
        let crit = self.pv(b"criteria").map(|v| crate::text::nb(&v));
        let det = self.pv(b"details").map(|v| crate::text::nb(&v));
        self.nocr(b"desc", desc.as_deref())?;
        self.nocr(b"criteria", crit.as_deref())?;
        self.nocr(b"details", det.as_deref())?;
        let refs = self.recs_refs(b"refs")?;
        self.refs_check(&refs)?;
        let it = Item { kind: Some(Kind::Task), slug: Some(s.clone()), status: Some(b"TODO".to_vec()), objective: Some(ob), refs, desc, crit, det, ..Default::default() };
        self.append(&u, b"backlog", BlockKind::Backlog, &item_text(&it, None), false);
        self.stage_art(&u, b"backlog")?;
        self.commit()?;
        let i = self.art(&u, b"backlog").find_task(&s).unwrap();
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"task\":", &task_json(self.art(&u, b"backlog"), i), b"}"]))
    }

    pub(crate) fn f_task_update(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let s = self.arg(0).to_vec();
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[b"backlog".to_vec()], false, false, None, 1)?;
        self.not_closed(&u)?;
        let i = self.art(&u, b"backlog").find_task(&s).ok_or_else(|| self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"task '", &s, b"' not found in unit '", &u, b"'"])))?;
        if let Some(ob) = self.pv(b"objective") {
            self.oneline(b"objective", &ob)?;
        }
        let refs = self.plist(b"refs")?;
        if let Some(rs) = &refs {
            for r in rs {
                self.oneline(b"refs element", r)?;
            }
        }
        self.nocr(b"desc", self.payload.get(&b"desc".to_vec()).map(|v| v.as_slice()))?;
        self.nocr(b"criteria", self.payload.get(&b"criteria".to_vec()).map(|v| v.as_slice()))?;
        self.nocr(b"details", self.payload.get(&b"details".to_vec()).map(|v| v.as_slice()))?;
        {
            let k = crate::ops::key(&u, b"backlog");
            let ob = self.pv(b"objective");
            let desc = self.pv(b"desc");
            let crit = self.pv(b"criteria");
            let det = self.pv(b"details");
            let art = self.arts.get_mut(&k).unwrap();
            if let Some(ob) = ob {
                art.items[i].objective = Some(ob);
            }
            if let Some(rs) = refs {
                art.items[i].refs = rs;
            }
            if let Some(v) = desc {
                art.items[i].desc = Some(crate::text::nb(&v));
            }
            if let Some(v) = crit {
                art.items[i].crit = Some(crate::text::nb(&v));
            }
            if let Some(v) = det {
                art.items[i].det = Some(crate::text::nb(&v));
            }
        }
        self.rewrite_item(&u, b"backlog", BlockKind::Backlog, i);
        self.stage_art(&u, b"backlog")?;
        self.commit()?;
        let i = self.art(&u, b"backlog").find_task(&s).unwrap();
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"task\":", &task_json(self.art(&u, b"backlog"), i), b"}"]))
    }

    pub(crate) fn task_status(&mut self, u: &[u8], s: &[u8], new: &[u8], allow: &[&[u8]], fn_name: &[u8]) -> Result<usize, Fail> {
        self.fetch_unit(u, &[b"backlog".to_vec()], false, false, None, 1)?;
        self.not_closed(u)?;
        let i = self.art(u, b"backlog").find_task(s).ok_or_else(|| self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"task '", s, b"' not found in unit '", u, b"'"])))?;
        let cur = self.art(u, b"backlog").items[i].status().to_vec();
        if !allow.iter().any(|a| *a == cur.as_slice()) {
            let allowed = allow.iter().map(|a| String::from_utf8_lossy(a).to_string()).collect::<Vec<_>>().join(" or ");
            return Err(self.refuse(
                1,
                b"ERR_INVALID_TRANSITION",
                &q_join(&[b"task '", s, b"' is ", &cur, b"; ", fn_name, b" moves only from ", allowed.as_bytes()]),
            ));
        }
        {
            let k = crate::ops::key(u, b"backlog");
            self.arts.get_mut(&k).unwrap().items[i].status = Some(new.to_vec());
        }
        self.rewrite_item(u, b"backlog", BlockKind::Backlog, i);
        Ok(i)
    }

    pub(crate) fn f_task_start(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let s = self.arg(0).to_vec();
        self.lock_unit(&u)?;
        self.task_status(&u, &s, b"IN_PROGRESS", &[b"TODO"], b"task.start")?;
        self.stage_art(&u, b"backlog")?;
        self.commit()?;
        let i = self.art(&u, b"backlog").find_task(&s).unwrap();
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"task\":", &taskitem_json(&self.art(&u, b"backlog").items[i]), b"}"]))
    }

    pub(crate) fn f_task_complete(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let s = self.arg(0).to_vec();
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[b"backlog".to_vec(), b"journal".to_vec()], false, false, None, 1)?;
        self.not_closed(&u)?;
        let i = self.art(&u, b"backlog").find_task(&s).ok_or_else(|| self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"task '", &s, b"' not found in unit '", &u, b"'"])))?;
        let cur = self.art(&u, b"backlog").items[i].status().to_vec();
        if cur != b"TODO" && cur != b"IN_PROGRESS" {
            return Err(self.refuse(1, b"ERR_INVALID_TRANSITION", &q_join(&[b"task '", &s, b"' is ", &cur, b"; task.complete moves only from TODO or IN_PROGRESS"])));
        }
        let ev = self.need(b"evidence")?;
        let d = self.need(b"date")?;
        self.oneline(b"evidence", &ev)?;
        if !is_date(&d) {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"date takes YYYY-MM-DD"));
        }
        {
            let k = crate::ops::key(&u, b"backlog");
            self.arts.get_mut(&k).unwrap().items[i].status = Some(b"DONE".to_vec());
        }
        self.rewrite_item(&u, b"backlog", BlockKind::Backlog, i);
        let what = q_join(&[b"backlog/", &s, b": DONE (", &ev, b")"]);
        let r = self.receipt(&u, &what, &q_join(&[&d, b"-", &s, b"-completed"]))?;
        self.stage_art(&u, b"backlog")?;
        self.stage_art(&u, b"journal")?;
        self.commit()?;
        let i = self.art(&u, b"backlog").find_task(&s).unwrap();
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"task\":",
            &taskitem_json(&self.art(&u, b"backlog").items[i]),
            b",\"receipt\":",
            &entry_json(self.art(&u, b"journal"), r - 1, false),
            b"}",
        ]))
    }

    pub(crate) fn f_task_reopen(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let s = self.arg(0).to_vec();
        self.lock_unit(&u)?;
        self.task_status(&u, &s, b"TODO", &[b"IN_PROGRESS", b"DONE"], b"task.reopen")?;
        self.stage_art(&u, b"backlog")?;
        self.commit()?;
        let i = self.art(&u, b"backlog").find_task(&s).unwrap();
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"task\":", &taskitem_json(&self.art(&u, b"backlog").items[i]), b"}"]))
    }

    pub(crate) fn f_task_drop(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let s = self.arg(0).to_vec();
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[b"backlog".to_vec(), b"journal".to_vec()], false, false, None, 1)?;
        self.not_closed(&u)?;
        let i = self.art(&u, b"backlog").find_task(&s).ok_or_else(|| self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"task '", &s, b"' not found in unit '", &u, b"'"])))?;
        if self.art(&u, b"backlog").items[i].status() == b"IN_PROGRESS" {
            return Err(self.refuse(1, b"ERR_INVALID_TRANSITION", &q_join(&[b"task '", &s, b"' is IN_PROGRESS; task.drop moves only from TODO or DONE; reopen an IN_PROGRESS task before dropping it"])));
        }
        let d = self.need(b"date")?;
        if !is_date(&d) {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"date takes YYYY-MM-DD"));
        }
        let rs = self.pv(b"reason").unwrap_or_else(|| b"task dropped".to_vec());
        self.oneline(b"reason", &rs)?;
        self.drop_item(&u, b"backlog", BlockKind::Backlog, i);
        let what = q_join(&[b"backlog/", &s, b": DROPPED (", &rs, b")"]);
        let r = self.receipt(&u, &what, &q_join(&[&d, b"-", &s, b"-dropped"]))?;
        self.stage_art(&u, b"backlog")?;
        self.stage_art(&u, b"journal")?;
        self.commit()?;
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"slug\":", &jstr(&s), b",\"receipt\":", &entry_json(self.art(&u, b"journal"), r - 1, false), b"}"]))
    }

    pub(crate) fn f_task_list(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let st = self.arg(0).to_vec();
        self.fetch_unit(&u, &[b"backlog".to_vec()], false, false, None, 1)?;
        let a = self.art(&u, b"backlog");
        let mut o = vec![b'['];
        let mut first = true;
        for it in &a.items {
            if it.kind() != Kind::Task || !(st == b"all" || it.status() == st.as_slice()) {
                continue;
            }
            if !first {
                o.push(b',');
            }
            first = false;
            o.extend_from_slice(&taskitem_json(it));
        }
        o.push(b']');
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"tasks\":", &o, b"}"]))
    }

    pub(crate) fn f_task_get(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let s = self.arg(0).to_vec();
        if !ident_valid(&s) {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"malformed task slug '", &s, b"'"])));
        }
        self.fetch_unit(&u, &[b"backlog".to_vec()], false, false, None, 1)?;
        let i = self.art(&u, b"backlog").find_task(&s).ok_or_else(|| self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"task '", &s, b"' not found in unit '", &u, b"'"])))?;
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"task\":", &task_json(self.art(&u, b"backlog"), i), b"}"]))
    }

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
                    return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"malformed slug '", &s, b"'"])));
                }
                if self.art(&u, b"journal").held(&s).is_some() {
                    return Err(self.refuse(1, b"ERR_ENTITY_EXISTS", &q_join(&[b"entry '", &s, b"' already exists in unit '", &u, b"'"])));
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
            Some(_) => return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"knowledge takes true or false")),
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
            let kind = self.pv(&q_join(&[b"closers.", c.to_string().as_bytes(), b".kind"])).unwrap_or_default();
            if kind != b"CLOSES" && kind != b"SUPERSEDES" {
                return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"closers.", c.to_string().as_bytes(), b".kind takes CLOSES or SUPERSEDES"])));
            }
            let targets = self.plist(&q_join(&[b"closers.", c.to_string().as_bytes(), b".targets"]))?.unwrap_or_default();
            if targets.is_empty() {
                return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"closers.", c.to_string().as_bytes(), b" names no target"])));
            }
            let verdict = self.pv(&q_join(&[b"closers.", c.to_string().as_bytes(), b".verdict"])).filter(|v| !v.is_empty());
            let reason = self.pv(&q_join(&[b"closers.", c.to_string().as_bytes(), b".reason"])).filter(|v| !v.is_empty());
            if let Some(v) = &verdict {
                if !matches!(v.as_slice(), b"done" | b"superseded" | b"dropped" | b"folded" | b"harvested" | b"discarded") {
                    return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"closers verdict takes done, superseded, dropped, folded, harvested, or discarded"));
                }
            }
            if let Some(r) = &reason {
                self.oneline(b"reason", r)?;
                if r.contains(&b'(') || r.contains(&b')') {
                    return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"closers reason holds a parenthesis"));
                }
            }
            if verdict.is_some() && reason.is_none() {
                return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"closers.", c.to_string().as_bytes(), b" carries a verdict without a reason"])));
            }
            for t in &targets {
                if !is_date_slug(t) {
                    return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"closer target '", t, b"' is not a date-slug"])));
                }
                if self.art(&u, b"journal").held(t).is_none() {
                    return Err(self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"entry '", t, b"' not found in unit '", &u, b"'"])));
                }
                let live = self.art(&u, b"journal").live_flag(t);
                if verdict.as_deref() != Some(b"harvested") && verdict.as_deref() != Some(b"discarded") && live {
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
            cls.push(crate::model::Closer { kind, targets, verdict, reason, xt: None, line: 0 });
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
        let it = Item { kind: Some(Kind::Entry), slug: Some(slug), anchor: Some(anchor), what: Some(what), group, rhythm, thread, know, refs, closers: cls, ..Default::default() };
        self.add_entry(&u, &it)?;
        self.stage_art(&u, b"journal")?;
        self.commit()?;
        let a = self.art(&u, b"journal");
        let last = a.items.len() - 1;
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"entry\":", &entry_json(a, last, false), b"}"]))
    }

    pub(crate) fn f_entry_get(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let s = self.arg(0).to_vec();
        self.fetch_unit(&u, &[b"journal".to_vec()], false, false, None, 1)?;
        let i = self.art(&u, b"journal").last_occurrence(&s).ok_or_else(|| self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"entry '", &s, b"' not found in unit '", &u, b"'"])))?;
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"entry\":", &entry_json(self.art(&u, b"journal"), i, true), b"}"]))
    }

    pub(crate) fn f_entry_list(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        self.fetch_unit(&u, &[b"journal".to_vec()], false, false, None, 1)?;
        let mut anchor: Option<Vec<u8>> = None;
        let mut group: Option<Vec<u8>> = None;
        for a in &self.args {
            if let Some(v) = a.strip_prefix(b"--anchor=") {
                anchor = Some(v.to_vec());
            } else if let Some(v) = a.strip_prefix(b"--group=") {
                group = Some(v.to_vec());
            }
        }
        let a = self.art(&u, b"journal");
        let mut o = vec![b'['];
        let mut first = true;
        for it in &a.items {
            if it.kind() != Kind::Entry {
                continue;
            }
            if anchor.as_ref().is_some_and(|x| it.anchor.as_ref() != Some(x)) {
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
        Ok(q_join(&[b"{\"unit\":", &jstr(&u), b",\"entries\":", &o, b"}"]))
    }

    pub(crate) fn f_entry_closure(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let s = self.arg(0).to_vec();
        self.fetch_unit(&u, &[b"journal".to_vec()], false, false, None, 1)?;
        let a = self.art(&u, b"journal");
        let last = a.last_occurrence(&s).ok_or_else(|| self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"entry '", &s, b"' not found in unit '", &u, b"'"])))?;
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

    // ---- findings ----
    pub(crate) fn add_finding(&mut self, u: &[u8], it: &Item) {
        self.append(u, b"knowledge", BlockKind::Knowledge, &item_text(it, None), false);
    }
}
