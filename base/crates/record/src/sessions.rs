//! The session's operations: the listing, the load and its reference units, the board, the audit,
//! the stamp, the objective, the references, the close, and the reopen.

use crate::audit::audit_json;
use crate::engine::{ident_valid, Engine};
use crate::model::is_date;
use crate::model::{
    anchor_json, backlog_json, board_json, entry_json, item_text, jstr_list, knowledge_json,
    last_event, state_json, BlockKind, Closer, Item, Kind, State,
};
use crate::store::Fail;
use crate::text::{jbool, jstr, q_join};

impl Engine {
    // ---- session ----
    pub(crate) fn f_session_create(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        if !ident_valid(&u) {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"malformed unit '", &u, b"'"]),
            ));
        }
        let ob = self.need(b"objective")?;
        let att = self.need(b"attention")?;
        self.oneline(b"objective", &ob)?;
        self.oneline(b"attention", &att)?;
        let repos = self.recs_refs(b"repos")?;
        self.lock_unit(&u)?;
        let keys = self.store.list(&q_join(&[&u, b"/"])).map_err(|f| {
            self.store_fail(
                f,
                b"store.list",
                b"the storage layer list failed (ERR_STORAGE_READ)",
            )
        })?;
        if !keys.is_empty() {
            return Err(self.refuse(
                1,
                b"ERR_ENTITY_EXISTS",
                &q_join(&[b"unit '", &u, b"' already exists"]),
            ));
        }
        let st = State {
            status: b"ACTIVE".to_vec(),
            anchor: b"A1".to_vec(),
            has_anchor_line: true,
            objective: ob,
            repos,
            ..State::default()
        };
        self.put_art(&u, b"state", None, &st.text());
        self.put_art(&u, b"backlog", Some(BlockKind::Backlog), b"");
        self.put_art(&u, b"knowledge", Some(BlockKind::Knowledge), b"");
        let anchor = Item {
            kind: Some(Kind::Anchor),
            anchor: Some(b"A1".to_vec()),
            cont: Some(b"A0".to_vec()),
            att: Some(att),
            ..Default::default()
        };
        self.put_art(
            &u,
            b"journal",
            Some(BlockKind::Journal),
            &item_text(&anchor, None),
        );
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
        o.extend_from_slice(if self.units.is_empty() {
            b"\"absent\"".as_slice()
        } else {
            b"\"present\"".as_slice()
        });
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
            o.extend_from_slice(&crate::text::jstr_opt(
                last_event(self.art(u, b"journal")).as_deref(),
            ));
            o.push(b'}');
        }
        o.extend_from_slice(b"]}");
        Ok(o)
    }

    pub(crate) fn active_listing(&self, u: &[u8], aa: bool) -> Vec<u8> {
        let mut j = state_json(u, &self.state_of(u));
        j.pop();
        if !aa {
            j.extend_from_slice(
                b",\"next_task\":null,\"task_count\":null,\"backlog_present\":null}",
            );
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
            Some((s, st)) => j.extend_from_slice(&q_join(&[
                b"{\"slug\":",
                &jstr(&s),
                b",\"status\":",
                &jstr(&st),
                b"}",
            ])),
            None => j.extend_from_slice(b"null"),
        }
        j.extend_from_slice(&q_join(&[
            b",\"task_count\":",
            count.to_string().as_bytes(),
            b",\"backlog_present\":",
            jbool(kb.preamble.is_some()),
        ]));
        j.push(b'}');
        j
    }

    pub(crate) fn f_session_active(&mut self) -> Result<Vec<u8>, Fail> {
        let named = if self.unit.is_empty() {
            None
        } else {
            Some(self.unit.clone())
        };
        if !self.args.is_empty() {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"unexpected argument '", &self.args[0], b"'"]),
            ));
        }
        if let Some(u) = &named {
            if !ident_valid(u) {
                return Err(self.refuse(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &q_join(&[b"malformed unit '", u, b"'"]),
                ));
            }
            self.fetch_unit(u, &[], false, false, None, 0)?;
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
        o.extend_from_slice(if units.is_empty() {
            b"\"absent\"".as_slice()
        } else {
            b"\"present\"".as_slice()
        });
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

    pub(crate) fn refload_out(&self, u: &[u8]) -> Vec<u8> {
        if !self.units.iter().any(|x| x == u) {
            return q_join(&[
                b"{\"unit\":",
                &jstr(u),
                b",\"present\":false,\"knowledge\":null,\"board\":null}",
            ]);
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
        self.fetch_exact(
            &u,
            &[
                b"backlog".to_vec(),
                b"knowledge".to_vec(),
                b"journal".to_vec(),
            ],
        )?;
        for r in &refs {
            if !ident_valid(r) || r == &u {
                continue;
            }
            if self.held(r)? {
                self.fetch_unit(
                    r,
                    &[
                        b"backlog".to_vec(),
                        b"knowledge".to_vec(),
                        b"journal".to_vec(),
                    ],
                    false,
                    false,
                    None,
                    0,
                )?;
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
        if u.is_empty() {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"missing the unit"));
        }
        let mut all = vec![u.clone()];
        all.extend(self.args.iter().cloned());
        for r in &all {
            if !ident_valid(r) {
                return Err(self.refuse(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &q_join(&[b"malformed unit '", r, b"'"]),
                ));
            }
            if !self.held(r)? {
                return Err(self.refuse(
                    1,
                    b"ERR_ENTITY_NOT_FOUND",
                    &q_join(&[b"unit '", r, b"' not found"]),
                ));
            }
        }
        for r in &all {
            self.fetch_unit(
                r,
                &[
                    b"backlog".to_vec(),
                    b"knowledge".to_vec(),
                    b"journal".to_vec(),
                ],
                false,
                false,
                None,
                0,
            )?;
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
        self.fetch_unit(
            u,
            &[b"backlog".to_vec(), b"journal".to_vec()],
            false,
            false,
            None,
            1,
        )?;
        if !self.art(u, b"journal").present {
            return Err(self.refuse(
                1,
                b"ERR_ENTITY_NOT_FOUND",
                &q_join(&[b"artifact 'journal' not found in unit '", u, b"'"]),
            ));
        }
        Ok(())
    }

    pub(crate) fn f_session_board(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        self.fetch_journal_unit(&u)?;
        Ok(board_json(
            &u,
            self.art(&u, b"backlog"),
            self.art(&u, b"journal"),
            true,
        ))
    }

    pub(crate) fn f_session_audit(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        self.fetch_journal_unit(&u)?;
        Ok(audit_json(
            &u,
            self.art(&u, b"backlog"),
            self.art(&u, b"journal"),
        ))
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
        if !st.anchor.starts_with(b"A")
            || !st.anchor[1..].iter().all(u8::is_ascii_digit)
            || !st.has_anchor_line
        {
            return Err(self.refuse(
                2,
                b"ERR_STORAGE_CORRUPT",
                &q_join(&[
                    b"the state's current_anchor '",
                    &st.anchor,
                    b"' is not A<N>",
                ]),
            ));
        }
        let old = st.anchor.clone();
        let n = format!(
            "A{}",
            String::from_utf8_lossy(&st.anchor[1..])
                .parse::<u64>()
                .unwrap_or(0)
                + 1
        );
        st.anchor = n.clone().into_bytes();
        self.st_write(&u, &st);
        let anchor = Item {
            kind: Some(Kind::Anchor),
            anchor: Some(n.clone().into_bytes()),
            adate: Some(dt),
            ..Default::default()
        };
        self.append(
            &u,
            b"journal",
            BlockKind::Journal,
            &item_text(&anchor, None),
            true,
        )?;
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
            &anchor_json(
                self.art(&u, b"journal"),
                self.art(&u, b"journal").items.len() - 1,
            ),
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
        let mut targets = Vec::new();
        for it in &self.art(&u, b"journal").items {
            if it.kind() == Kind::Entry
                && it.closed_by == 0
                && it
                    .what
                    .as_deref()
                    .is_some_and(|w| w.starts_with(b"objective reworded from \""))
            {
                targets.push(it.slug().to_vec());
            }
        }
        let mut closers = Vec::new();
        if !targets.is_empty() {
            closers.push(Closer {
                kind: b"CLOSES".to_vec(),
                targets,
                verdict: Some(b"superseded".to_vec()),
                reason: Some(b"reworded again".to_vec()),
                xt: None,
                ..Default::default()
            });
        }
        let what = q_join(&[b"objective reworded from \"", &old, b"\" to \"", &ob, b"\""]);
        let r = self.receipt(&u, &what, &q_join(&[&dt, b"-objective"]), &closers)?;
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
            if !ident_valid(a) {
                return Err(self.refuse(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &q_join(&[b"malformed unit '", a, b"'"]),
                ));
            }
            if !self.units.iter().any(|x| x == a) {
                return Err(self.refuse(
                    1,
                    b"ERR_ENTITY_NOT_FOUND",
                    &q_join(&[b"unit '", a, b"' not found"]),
                ));
            }
            v.push(a.clone());
        }
        let mut st = self.state_of(&u);
        st.ref_sessions = Some(v.clone());
        self.st_write(&u, &st);
        self.stage_art(&u, b"state")?;
        self.commit()?;
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"ref_sessions\":[",
            &jstr_list(&v),
            b"]}",
        ]))
    }

    pub(crate) fn f_session_close(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        self.lock_unit(&u)?;
        // the backlog and the journal are read as the shell's parse_unit read them: an absent
        // journal closes the unit with no threads, never refusing
        self.fetch_unit(
            &u,
            &[b"backlog".to_vec(), b"journal".to_vec()],
            false,
            false,
            None,
            1,
        )?;
        let mut st = self.state_of(&u);
        if st.status != b"ACTIVE" {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_TRANSITION",
                &q_join(&[
                    b"unit '",
                    &u,
                    b"' is ",
                    &st.status,
                    b"; session.close moves only from ACTIVE",
                ]),
            ));
        }
        st.status = b"CLOSED".to_vec();
        self.st_write(&u, &st);
        self.stage_art(&u, b"state")?;
        self.commit()?;
        let kb = self.art(&u, b"backlog");
        let open: Vec<Vec<u8>> = kb
            .items
            .iter()
            .filter(|it| it.kind() == Kind::Task && it.status() != b"DONE")
            .map(|it| it.slug().to_vec())
            .collect();
        let audit = audit_json(&u, kb, self.art(&u, b"journal"));
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"status\":\"CLOSED\",\"open_tasks\":[",
            &jstr_list(&open),
            b"],\"audit\":",
            &audit,
            b"}",
        ]))
    }

    pub(crate) fn f_session_reopen(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[], false, false, None, 1)?;
        let mut st = self.state_of(&u);
        if st.status != b"CLOSED" {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_TRANSITION",
                &q_join(&[
                    b"unit '",
                    &u,
                    b"' is ",
                    &st.status,
                    b"; session.reopen moves only from CLOSED",
                ]),
            ));
        }
        st.status = b"ACTIVE".to_vec();
        self.st_write(&u, &st);
        self.stage_art(&u, b"state")?;
        self.commit()?;
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"status\":\"ACTIVE\"}",
        ]))
    }

    pub(crate) fn f_session_units(&mut self) -> Result<Vec<u8>, Fail> {
        let repo = self.unit.clone();
        if repo.is_empty() {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"missing the repo"));
        }
        if !(repo[0].is_ascii_alphanumeric() || matches!(repo[0], b'.' | b'_' | b'-'))
            || !repo
                .iter()
                .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-' | b'/'))
        {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"malformed repo '", &repo, b"'"]),
            ));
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
        Ok(q_join(&[
            b"{\"repo\":",
            &jstr(&repo),
            b",\"units\":[",
            &out,
            b"],\"known_repos\":[",
            &jstr_list(&known),
            b"]}",
        ]))
    }
}
