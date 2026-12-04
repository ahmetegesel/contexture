//! The referrers: the REF and REFS values of every unit's artifacts that name a target.

use crate::engine::{ident_valid, Engine};
use crate::store::Fail;
use crate::text::{jstr, q_join};

/// One refs-to row.
pub(crate) struct Row {
    pub(crate) unit: Vec<u8>,
    pub(crate) kind: &'static [u8],
    pub(crate) id: Vec<u8>,
    pub(crate) reference: Vec<u8>,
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
    pub(crate) fn refs_rows(&mut self, u: &[u8], target: &[u8]) -> Result<Vec<Row>, Fail> {
        self.fetch_unit(u, &[], true, false, None, 0)?;
        let mut parts: Vec<Vec<u8>> = self
            .arts
            .keys()
            .filter_map(|k| {
                let bar = k.iter().position(|&c| c == b'|')?;
                let (unit, part) = (&k[..bar], &k[bar + 1..]);
                (unit == u).then(|| part.to_vec())
            })
            .collect();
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
                    let Some(sl) = rest.iter().position(|&c| c == b'/') else {
                        continue;
                    };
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
                        inrefs = t.starts_with(b"REFS")
                            && t[4..].iter().all(|&c| c == b' ' || c == b'\t' || c == b':');
                        continue;
                    }
                    if t.starts_with(b"  TASKS:") || t.starts_with(b"  DECISIONS:") {
                        let v = t
                            .iter()
                            .position(|&c| c == b':')
                            .map(|p| &t[p + 1..])
                            .unwrap_or_default();
                        for item in v
                            .split(|&c| c == b',')
                            .map(|x| x.trim_ascii())
                            .filter(|x| !x.is_empty())
                        {
                            let w = item
                                .split(|&c| c == b' ' || c == b'\t')
                                .next()
                                .unwrap_or_default();
                            if want(w, target) {
                                rows.push(Row {
                                    unit: u.to_vec(),
                                    kind,
                                    id: lane.clone(),
                                    reference: w.to_vec(),
                                });
                            }
                        }
                        continue;
                    }
                    if inrefs && t.first().is_some_and(|&c| c == b' ' || c == b'\t') {
                        let w = t.trim_ascii_start();
                        let w = w
                            .split(|&c| c == b' ' || c == b'\t')
                            .next()
                            .unwrap_or_default();
                        if !w.is_empty() && want(w, target) {
                            rows.push(Row {
                                unit: u.to_vec(),
                                kind,
                                id: lane.clone(),
                                reference: w.to_vec(),
                            });
                        }
                    }
                    continue;
                }
                if t.starts_with(b"@task ")
                    || t.starts_with(b"@entry ")
                    || t.starts_with(b"@finding ")
                {
                    let mut ws = t[1..]
                        .split(|&c| c == b' ' || c == b'\t')
                        .filter(|w| !w.is_empty());
                    let _ty = ws.next().unwrap_or_default();
                    let idw = ws.next().unwrap_or_default();
                    id = if kind == b"lane_entry" {
                        q_join(&[&lane, b"/", idw])
                    } else {
                        idw.to_vec()
                    };
                    continue;
                }
                if t.starts_with(b"  REF:") {
                    let v = strip_quotes(t[6..].trim_ascii());
                    if want(v.as_slice(), target) {
                        rows.push(Row {
                            unit: u.to_vec(),
                            kind,
                            id: id.clone(),
                            reference: v,
                        });
                    }
                    continue;
                }
                if kind == b"task" && t.starts_with(b"  REFS:") {
                    let mut v = t[7..].trim_ascii();
                    if v.first() == Some(&b'[') && v.last() == Some(&b']') && v.len() >= 2 {
                        v = &v[1..v.len() - 1];
                    }
                    for item in v
                        .split(|&c| c == b',')
                        .map(|x| x.trim_ascii())
                        .filter(|x| !x.is_empty())
                    {
                        let w = strip_quotes(item);
                        if want(w.as_slice(), target) {
                            rows.push(Row {
                                unit: u.to_vec(),
                                kind,
                                id: id.clone(),
                                reference: w,
                            });
                        }
                    }
                }
            }
        }
        Ok(rows)
    }

    /// The referrers of a unit or a full address, one row per finding.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the target is empty, the flags are malformed, or a read refuses.
    pub fn f_refs_to(&mut self) -> Result<Vec<u8>, Fail> {
        let target = self.unit.clone();
        if target.is_empty() || self.args.len() > 1 {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                b"session.refs_to takes the target and an optional all",
            ));
        }
        let all = match self.args.first() {
            None => false,
            Some(a) if a == b"all" => true,
            Some(a) => {
                return Err(self.refuse(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &q_join(&[
                        b"session.refs_to takes all or nothing after the target: '",
                        a,
                        b"'",
                    ]),
                ));
            }
        };
        if target.contains(&b'#') {
            // a full address
        } else if !ident_valid(&target) {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"malformed target '", &target, b"'"]),
            ));
        }
        self.fetch_all(false)?;
        let scope: Vec<Vec<u8>> = if all {
            self.units.clone()
        } else {
            self.active_units()
        };
        let mut referrers: Vec<Vec<u8>> = Vec::new();
        if !target.contains(&b'#') {
            for u in &scope {
                if self
                    .state_of(u)
                    .ref_sessions
                    .as_ref()
                    .is_some_and(|rs| rs.iter().any(|r| r == &target))
                {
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
