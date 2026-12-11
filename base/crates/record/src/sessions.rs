//! The session's reads: the listing, the active listing, the board, the audit, and every unit by
//! repo. The unit's first write, the load and its reference units, the stamp, the objective, the
//! refs, the close, and the reopen answer from the door over the same core and loop.

use crate::audit::audit_json;
use crate::engine::{ident_valid, Engine};
use crate::model::{board_json, jstr_list, last_event, state_json, Kind};
use crate::store::Fail;
use crate::text::{jbool, jstr, q_join};

impl Engine {
    // ---- session ----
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
