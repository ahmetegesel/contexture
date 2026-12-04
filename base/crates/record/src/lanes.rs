//! The lanes: create, record, write_report, and get.

use crate::engine::{ident_valid, Engine};
use crate::model::{item_text, laneentry_json, BlockKind, Item, Kind};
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

    pub(crate) fn f_lane_create(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let l = self.arg(0).to_vec();
        let replace = self.arg(1) == b"replace";
        if !ident_valid(&l) {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"malformed lane '", &l, b"'"]),
            ));
        }
        if self.args.len() > 2 {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"unexpected argument '", &self.args[2], b"'"]),
            ));
        }
        if self.args.len() == 2 && !replace {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[
                    b"lane.create takes the mode replace: '",
                    &self.args[1],
                    b"'",
                ]),
            ));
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
            return Ok(q_join(&[
                b"{\"unit\":",
                &jstr(&u),
                b",\"lane\":",
                &jstr(&l),
                b"}",
            ]));
        }
        if self.lanes.iter().any(|(x, y)| x == &u && y == &l) {
            return Err(self.refuse(
                1,
                b"ERR_ENTITY_EXISTS",
                &q_join(&[b"lane '", &l, b"' already exists in unit '", &u, b"'"]),
            ));
        }
        self.stage_doc(&q_join(&[b"lanes/", &l, b"/recipe.md"]), &doc)?;
        self.put_art(
            &u,
            &q_join(&[b"lane/", &l, b"/journal"]),
            Some(BlockKind::LaneJournal),
            b"",
        );
        self.stage_art(&u, &q_join(&[b"lane/", &l, b"/journal"]))?;
        self.commit()?;
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"lane\":",
            &jstr(&l),
            b"}",
        ]))
    }

    pub(crate) fn f_lane_record(&mut self) -> Result<Vec<u8>, Fail> {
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
        self.fetch_unit(&u, &[], false, false, Some(&l), 1)?;
        self.not_closed(&u)?;
        self.lane_needed(&u, &l)?;
        let part = q_join(&[b"lane/", &l, b"/journal"]);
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
                if self.art(&u, &part).held(&s).is_some() {
                    return Err(self.refuse(
                        1,
                        b"ERR_ENTITY_EXISTS",
                        &q_join(&[
                            b"lane entry '",
                            &l,
                            b"/",
                            &s,
                            b"' already exists in unit '",
                            &u,
                            b"'",
                        ]),
                    ));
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
        let it = Item {
            kind: Some(Kind::Entry),
            slug: Some(slug),
            what: Some(what),
            thread: th,
            refs,
            ..Default::default()
        };
        self.append(
            &u,
            &part,
            BlockKind::LaneJournal,
            &item_text(&it, None),
            false,
        )?;
        self.stage_art(&u, &part)?;
        self.commit()?;
        let i = self.art(&u, &part).items.len() - 1;
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"lane\":",
            &jstr(&l),
            b",\"entry\":",
            &laneentry_json(self.art(&u, &part), i, &l),
            b"}",
        ]))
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
