//! The findings' two reads: get and list. The four writes moved to the pure core and the shared
//! loop; this file keeps today's read path until its own lane separates it.

use crate::engine::Engine;
use crate::model::{finding_json, findingitem_json, Kind};
use crate::store::Fail;
use crate::text::{jstr, q_join};

fn finding_name_ok(s: &[u8]) -> bool {
    !s.is_empty()
        && s[0].is_ascii_alphanumeric()
        && s.iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-'))
}

impl Engine {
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
            if active && a.successor(it.name()).is_some() {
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
}
