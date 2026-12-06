//! The tasks: add, update, start, complete, reopen, drop, list, and get.

use crate::engine::{ident_valid, Engine};
use crate::model::is_date;
use crate::model::{entry_json, item_text, task_json, taskitem_json, BlockKind, Item, Kind};
use crate::store::Fail;
use crate::text::{jstr, q_join};

impl Engine {
    // ---- tasks ----
    pub(crate) fn f_task_add(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let s = self.arg(0).to_vec();
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[b"backlog".to_vec()], false, false, None, 1)?;
        self.not_closed(&u)?;
        if self.art(&u, b"backlog").find_task(&s).is_ok() {
            return Err(self.refuse(
                1,
                b"ERR_ENTITY_EXISTS",
                &q_join(&[b"task '", &s, b"' already exists in unit '", &u, b"'"]),
            ));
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
        let it = Item {
            kind: Some(Kind::Task),
            slug: Some(s.clone()),
            status: Some(b"TODO".to_vec()),
            objective: Some(ob),
            refs,
            desc,
            crit,
            det,
            ..Default::default()
        };
        self.append(
            &u,
            b"backlog",
            BlockKind::Backlog,
            &item_text(&it, None),
            false,
        )?;
        self.stage_art(&u, b"backlog")?;
        self.commit()?;
        let i = self
            .art(&u, b"backlog")
            .find_task(&s)
            .map_err(|_| self.missing(b"task", &s, &u))?;
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"task\":",
            &task_json(self.art(&u, b"backlog"), i),
            b"}",
        ]))
    }

    pub(crate) fn f_task_update(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let s = self.arg(0).to_vec();
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[b"backlog".to_vec()], false, false, None, 1)?;
        self.not_closed(&u)?;
        let i = self
            .art(&u, b"backlog")
            .find_task(&s)
            .map_err(|_| self.missing(b"task", &s, &u))?;
        if let Some(ob) = self.pv(b"objective") {
            self.oneline(b"objective", &ob)?;
        }
        let refs = self.plist(b"refs")?;
        if let Some(rs) = &refs {
            for r in rs {
                self.oneline(b"refs element", r)?;
            }
        }
        self.nocr(
            b"desc",
            self.payload.get(b"desc".as_slice()).map(|v| v.as_slice()),
        )?;
        self.nocr(
            b"criteria",
            self.payload
                .get(b"criteria".as_slice())
                .map(|v| v.as_slice()),
        )?;
        self.nocr(
            b"details",
            self.payload
                .get(b"details".as_slice())
                .map(|v| v.as_slice()),
        )?;
        {
            let k = crate::engine::key(&u, b"backlog");
            let ob = self.pv(b"objective");
            let desc = self.pv(b"desc");
            let crit = self.pv(b"criteria");
            let det = self.pv(b"details");
            let Some(art) = self.arts.get_mut(&k) else {
                return Err(self.refuse(
                    2,
                    b"ERR_STORAGE_WRITE",
                    b"the task's backlog artifact is not loaded",
                ));
            };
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
        let i = self
            .art(&u, b"backlog")
            .find_task(&s)
            .map_err(|_| self.missing(b"task", &s, &u))?;
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"task\":",
            &task_json(self.art(&u, b"backlog"), i),
            b"}",
        ]))
    }

    pub(crate) fn task_status(
        &mut self,
        u: &[u8],
        s: &[u8],
        new: &[u8],
        allow: &[&[u8]],
        fn_name: &[u8],
    ) -> Result<usize, Fail> {
        self.fetch_unit(u, &[b"backlog".to_vec()], false, false, None, 1)?;
        self.not_closed(u)?;
        let i = self
            .art(u, b"backlog")
            .find_task(s)
            .map_err(|_| self.missing(b"task", s, u))?;
        let cur = self.art(u, b"backlog").items[i].status().to_vec();
        if !allow.contains(&cur.as_slice()) {
            let allowed = allow
                .iter()
                .map(|a| String::from_utf8_lossy(a).to_string())
                .collect::<Vec<_>>()
                .join(" or ");
            return Err(self.refuse(
                1,
                b"ERR_INVALID_TRANSITION",
                &q_join(&[
                    b"task '",
                    s,
                    b"' is ",
                    &cur,
                    b"; ",
                    fn_name,
                    b" moves only from ",
                    allowed.as_bytes(),
                ]),
            ));
        }
        {
            let k = crate::engine::key(u, b"backlog");
            let Some(art) = self.arts.get_mut(&k) else {
                return Err(self.refuse(
                    2,
                    b"ERR_STORAGE_WRITE",
                    b"the task's backlog artifact is not loaded",
                ));
            };
            art.items[i].status = Some(new.to_vec());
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
        let i = self
            .art(&u, b"backlog")
            .find_task(&s)
            .map_err(|_| self.missing(b"task", &s, &u))?;
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"task\":",
            &taskitem_json(&self.art(&u, b"backlog").items[i]),
            b"}",
        ]))
    }

    pub(crate) fn f_task_complete(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let s = self.arg(0).to_vec();
        self.lock_unit(&u)?;
        self.fetch_unit(
            &u,
            &[b"backlog".to_vec(), b"journal".to_vec()],
            false,
            false,
            None,
            1,
        )?;
        self.not_closed(&u)?;
        let i = self
            .art(&u, b"backlog")
            .find_task(&s)
            .map_err(|_| self.missing(b"task", &s, &u))?;
        let cur = self.art(&u, b"backlog").items[i].status().to_vec();
        if cur != b"TODO" && cur != b"IN_PROGRESS" {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_TRANSITION",
                &q_join(&[
                    b"task '",
                    &s,
                    b"' is ",
                    &cur,
                    b"; task.complete moves only from TODO or IN_PROGRESS",
                ]),
            ));
        }
        let ev = self.need(b"evidence")?;
        let d = self.need(b"date")?;
        self.oneline(b"evidence", &ev)?;
        if !is_date(&d) {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"date takes YYYY-MM-DD"));
        }
        {
            let k = crate::engine::key(&u, b"backlog");
            let Some(art) = self.arts.get_mut(&k) else {
                return Err(self.refuse(
                    2,
                    b"ERR_STORAGE_WRITE",
                    b"the task's backlog artifact is not loaded",
                ));
            };
            art.items[i].status = Some(b"DONE".to_vec());
        }
        self.rewrite_item(&u, b"backlog", BlockKind::Backlog, i);
        let what = q_join(&[b"backlog/", &s, b": DONE (", &ev, b")"]);
        let r = self.receipt(&u, &what, &q_join(&[&d, b"-", &s, b"-completed"]), &[])?;
        self.stage_art(&u, b"backlog")?;
        self.stage_art(&u, b"journal")?;
        self.commit()?;
        let i = self
            .art(&u, b"backlog")
            .find_task(&s)
            .map_err(|_| self.missing(b"task", &s, &u))?;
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
        let i = self
            .art(&u, b"backlog")
            .find_task(&s)
            .map_err(|_| self.missing(b"task", &s, &u))?;
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"task\":",
            &taskitem_json(&self.art(&u, b"backlog").items[i]),
            b"}",
        ]))
    }

    pub(crate) fn f_task_drop(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let s = self.arg(0).to_vec();
        self.lock_unit(&u)?;
        self.fetch_unit(
            &u,
            &[b"backlog".to_vec(), b"journal".to_vec()],
            false,
            false,
            None,
            1,
        )?;
        self.not_closed(&u)?;
        let i = self
            .art(&u, b"backlog")
            .find_task(&s)
            .map_err(|_| self.missing(b"task", &s, &u))?;
        if self.art(&u, b"backlog").items[i].status() == b"IN_PROGRESS" {
            return Err(self.refuse(1, b"ERR_INVALID_TRANSITION", &q_join(&[b"task '", &s, b"' is IN_PROGRESS; task.drop moves only from TODO or DONE; reopen an IN_PROGRESS task before dropping it"])));
        }
        let d = self.need(b"date")?;
        if !is_date(&d) {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"date takes YYYY-MM-DD"));
        }
        let rs = self
            .pv(b"reason")
            .unwrap_or_else(|| b"task dropped".to_vec());
        self.oneline(b"reason", &rs)?;
        self.drop_item(&u, b"backlog", BlockKind::Backlog, i);
        let what = q_join(&[b"backlog/", &s, b": DROPPED (", &rs, b")"]);
        let r = self.receipt(&u, &what, &q_join(&[&d, b"-", &s, b"-dropped"]), &[])?;
        self.stage_art(&u, b"backlog")?;
        self.stage_art(&u, b"journal")?;
        self.commit()?;
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"slug\":",
            &jstr(&s),
            b",\"receipt\":",
            &entry_json(self.art(&u, b"journal"), r - 1, false),
            b"}",
        ]))
    }

    pub(crate) fn f_task_list(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let st = self.arg(0).to_vec();
        if !matches!(st.as_slice(), b"TODO" | b"IN_PROGRESS" | b"DONE" | b"all") {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[
                    b"task.list takes TODO, IN_PROGRESS, DONE, or all: '",
                    &st,
                    b"'",
                ]),
            ));
        }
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
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"tasks\":",
            &o,
            b"}",
        ]))
    }

    pub(crate) fn f_task_get(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let s = self.arg(0).to_vec();
        if !ident_valid(&s) {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"malformed task slug '", &s, b"'"]),
            ));
        }
        self.fetch_unit(&u, &[b"backlog".to_vec()], false, false, None, 1)?;
        let i = self
            .art(&u, b"backlog")
            .find_task(&s)
            .map_err(|_| self.missing(b"task", &s, &u))?;
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"task\":",
            &task_json(self.art(&u, b"backlog"), i),
            b"}",
        ]))
    }
}
