//! The journal entries: record, get, list, and closure.

use ctx_storage::flags;

use crate::engine::Engine;
use crate::model::{entry_json, entryitem_json, Kind};
use crate::store::Fail;
use crate::text::{jbool, jstr, q_join};

impl Engine {
    // ---- entries ----
    pub(crate) fn f_entry_get(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let s = self.arg(0).to_vec();
        self.fetch_unit(&u, &[b"journal".to_vec()], false, false, None, 1)?;
        let i = self
            .art(&u, b"journal")
            .last_occurrence(&s)
            .ok_or_else(|| {
                self.refuse(
                    1,
                    b"ERR_ENTITY_NOT_FOUND",
                    &q_join(&[b"entry '", &s, b"' not found in unit '", &u, b"'"]),
                )
            })?;
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"entry\":",
            &entry_json(self.art(&u, b"journal"), i, true),
            b"}",
        ]))
    }

    pub(crate) fn f_entry_list(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        self.fetch_unit(&u, &[b"journal".to_vec()], false, false, None, 1)?;
        let mut anchor: Option<Vec<u8>> = None;
        let mut group: Option<Vec<u8>> = None;
        for a in &self.args {
            match flags::classify(a) {
                flags::Kind::Flag {
                    name: b"anchor",
                    value: Some(v),
                } => {
                    let Some(digits) = v.strip_prefix(b"A") else {
                        return Err(self.refuse(
                            1,
                            b"ERR_INVALID_ARGUMENT",
                            &q_join(&[b"unknown option '", a, b"'"]),
                        ));
                    };
                    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
                        return Err(self.refuse(
                            1,
                            b"ERR_INVALID_ARGUMENT",
                            &q_join(&[b"unknown option '", a, b"'"]),
                        ));
                    }
                    anchor = Some(v.to_vec());
                }
                flags::Kind::Flag {
                    name: b"group",
                    value: Some(v),
                } => {
                    if v.is_empty()
                        || !v[0].is_ascii_alphanumeric()
                        || !v
                            .iter()
                            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
                    {
                        return Err(self.refuse(
                            1,
                            b"ERR_INVALID_ARGUMENT",
                            &q_join(&[b"malformed group in '", a, b"'"]),
                        ));
                    }
                    group = Some(v.to_vec());
                }
                _ => {
                    return Err(self.refuse(
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        &q_join(&[b"unknown option '", a, b"'"]),
                    ));
                }
            }
        }
        let a = self.art(&u, b"journal");
        let mut o = vec![b'['];
        let mut first = true;
        for it in &a.items {
            if it.kind() != Kind::Entry {
                continue;
            }
            if anchor
                .as_ref()
                .is_some_and(|x| it.anchor.as_ref() != Some(x))
            {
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
        Ok(q_join(&[
            b"{\"unit\":",
            &jstr(&u),
            b",\"entries\":",
            &o,
            b"}",
        ]))
    }

    pub(crate) fn f_entry_closure(&mut self) -> Result<Vec<u8>, Fail> {
        let u = self.unit.clone();
        let s = self.arg(0).to_vec();
        self.fetch_unit(&u, &[b"journal".to_vec()], false, false, None, 1)?;
        let a = self.art(&u, b"journal");
        let last = a.last_occurrence(&s).ok_or_else(|| {
            self.refuse(
                1,
                b"ERR_ENTITY_NOT_FOUND",
                &q_join(&[b"entry '", &s, b"' not found in unit '", &u, b"'"]),
            )
        })?;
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
}
