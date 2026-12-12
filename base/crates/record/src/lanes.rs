//! The lanes: create, record, write_report, and get.

use crate::engine::{ident_valid, Engine};
use crate::model::{laneentry_json, Kind};
use crate::store::Fail;
use crate::text::{jstr, jstr_opt, q_join};

impl Engine {
    // ---- lanes ----
    pub(crate) fn lane_needed(&self, u: &[u8], l: &[u8]) -> Result<(), Fail> {
        if self.lanes.iter().any(|(x, y)| x == u && y == l) {
            Ok(())
        } else {
            Err(self.refuse(
                1,
                b"ERR_ENTITY_NOT_FOUND",
                &q_join(&[b"lane '", l, b"' not found in unit '", u, b"'"]),
            ))
        }
    }

    pub(crate) fn f_lane_write_report(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let l = self.arg(0).to_vec();
        if !ident_valid(&l) {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"malformed lane '", &l, b"'"]),
            ));
        }
        if self.args.len() > 1 {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"unexpected argument '", &self.args[1], b"'"]),
            ));
        }
        self.lock_unit(&u)?;
        self.fetch_unit(&u, &[], false, true, None, 1)?;
        self.not_closed(&u)?;
        self.lane_needed(&u, &l)?;
        let doc = self.doc.clone();
        self.stage_doc(&q_join(&[b"lanes/", &l, b"/report.md"]), &doc)?;
        self.commit()?;
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"lane\":",
            &jstr(&l),
            b",\"bytes\":",
            self.doc_size.to_string().as_bytes(),
            b"}",
        ]))
    }

    pub(crate) fn f_lane_get(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let l = self.arg(0).to_vec();
        let a = self.arg(1).to_vec();
        if !ident_valid(&l) {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"malformed lane '", &l, b"'"]),
            ));
        }
        if !matches!(a.as_slice(), b"recipe" | b"report" | b"journal") {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"lane.get takes recipe, journal, or report: '", &a, b"'"]),
            ));
        }
        if self.args.len() > 2 {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"unexpected argument '", &self.args[2], b"'"]),
            ));
        }
        self.fetch_unit(&u, &[], false, false, Some(&l), 1)?;
        self.lane_needed(&u, &l)?;
        let part = q_join(&[b"lane/", &l, b"/", &a]);
        if a == b"journal" {
            let j = self.art(&u, &part);
            let mut o = q_join(&[
                b"{\"unit\":",
                &jstr(&u),
                b",\"lane\":",
                &jstr(&l),
                b",\"artifact\":\"journal\",\"preamble\":",
                &jstr_opt(j.preamble.as_deref()),
                b",\"items\":[",
            ]);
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
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"lane\":",
            &jstr(&l),
            b",\"artifact\":",
            &jstr(&a),
            b",\"content\":",
            &crate::model::doc_json(j),
            b"}",
        ]))
    }
}
