//! The record's operations: every function of the unit module's data script, answering from
//! the parsed model and staging a write's changed artifacts for one all or none store batch.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::model::{item_text, next_kind, Art, BlockKind, Closer, Item, Kind, State};
use crate::store::{Fail, Store, Work};
use crate::text::{b64, escape, q_join};

/// The functions that take a unit, u_want_unit's set.
const NEEDS_UNIT: &[&[u8]] = &[
    b"session.create",
    b"session.load",
    b"session.board",
    b"session.audit",
    b"session.stamp",
    b"session.objective",
    b"session.close",
    b"session.reopen",
    b"task.add",
    b"task.update",
    b"task.start",
    b"task.complete",
    b"task.reopen",
    b"task.drop",
    b"task.get",
    b"task.list",
    b"entry.record",
    b"entry.get",
    b"entry.closure",
    b"finding.add",
    b"finding.update",
    b"finding.supersede",
    b"finding.drop",
    b"finding.get",
    b"finding.list",
    b"lane.create",
    b"lane.record",
    b"lane.write_report",
    b"lane.get",
    b"search.query",
];

pub(crate) fn key(unit: &[u8], part: &[u8]) -> Vec<u8> {
    q_join(&[unit, b"|", part])
}

/// Whether an identifier the record addresses follows its rule: a first ASCII alphanumeric,
/// then ASCII alphanumerics, underscores, and dashes only.
pub fn ident_valid(s: &[u8]) -> bool {
    !s.is_empty()
        && s[0].is_ascii_alphanumeric()
        && s.iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

fn empty() -> &'static Art {
    static E: OnceLock<Art> = OnceLock::new();
    E.get_or_init(Art::absent)
}

/// One record function's run: the function name, the unit, the arguments and payload, the
/// raw document when one is read, the store and scratch it works through, the artifacts and
/// units it holds, the warnings a call relays, and the writes it staged for one store batch.
pub struct Engine {
    /// The wire function this run answers, by its name in the record's data protocol.
    pub fn_name: Vec<u8>,
    /// The unit the function names, its second argument; empty for a function that takes none.
    pub unit: Vec<u8>,
    /// The function's arguments after the unit, in the order the caller gave them.
    pub args: Vec<Vec<u8>>,
    /// The request's stdin payload, key to value, for a function that reads a payload.
    pub payload: HashMap<Vec<u8>, Vec<u8>>,
    /// The store the run answers through.
    pub store: Store,
    /// The run's scratch and lock keeper.
    pub work: Work,
    /// The artifacts the run has read, by their unit and part key.
    pub arts: HashMap<Vec<u8>, Art>,
    /// The unit names the run has read, in read order.
    pub units: Vec<Vec<u8>>,
    /// The lanes the run has read, each as its unit and its lane name.
    pub lanes: Vec<(Vec<u8>, Vec<u8>)>,
    /// The writes staged for the run's one store batch, each its index, record path and unit.
    pub staged: Vec<(Vec<u8>, Vec<u8>, Vec<u8>)>,
    /// The warning the store relayed during the run, answered after it; empty when none.
    pub notice: Vec<u8>,
    /// The raw document's byte count, answered by lane.write_report.
    pub doc_size: usize,
    /// Whether the run captures its answer text; no current function sets it.
    pub capture: bool,
    /// The raw document lane.create or lane.write_report read from stdin; empty otherwise.
    pub doc: Vec<u8>,
    /// The answer text a capturing run holds; empty in every current run.
    pub captured: Vec<u8>,
}

impl Engine {
    pub fn label(&self) -> &[u8] {
        if self.fn_name.is_empty() {
            b"unit"
        } else {
            &self.fn_name
        }
    }

    pub fn refuse(&self, rc: i32, code: &[u8], msg: &[u8]) -> Fail {
        Fail::refuse(self.label(), rc, code, msg)
    }

    /// The caller's refusal for a lookup that found no item: the kind, the name and the unit
    /// read exactly as every task and finding refusal prints them.
    pub(crate) fn missing(&self, kind: &[u8], name: &[u8], unit: &[u8]) -> Fail {
        self.refuse(
            1,
            b"ERR_ENTITY_NOT_FOUND",
            &q_join(&[kind, b" '", name, b"' not found in unit '", unit, b"'"]),
        )
    }

    pub fn store_fail(&self, f: Fail, store_fn: &[u8], fallback: &[u8]) -> Fail {
        let mut msg: Vec<u8> = Vec::new();
        let prefix = q_join(&[store_fn, b": error: "]);
        for line in f.stderr.split(|&c| c == b'\n') {
            if line.starts_with(&prefix) {
                msg = line[prefix.len()..].to_vec();
                break;
            }
        }
        if msg.is_empty() {
            if let Some(first) = f.stderr.split(|&c| c == b'\n').next() {
                if first.starts_with(b"driver-resolver: ") {
                    msg = first.to_vec();
                }
            }
        }
        if msg.is_empty() {
            msg = fallback.to_vec();
        }
        Fail {
            rc: f.rc,
            stderr: q_join(&[self.label(), b": error: ", &msg, b"\n"]),
        }
    }

    pub fn arg(&self, i: usize) -> &[u8] {
        self.args.get(i).map(|a| a.as_slice()).unwrap_or_default()
    }

    /// u_extra `<total>`: the function takes at most the unit and `total` - 1 arguments; one more
    /// refuses naming it, as the shell's dispatch did before any read. `total` 0 is the function
    /// that takes nothing at all, its unit slot empty.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] naming an argument past the function's count.
    pub fn args_at_most(&self, total: usize) -> Result<(), Fail> {
        if total == 0 {
            if self.unit.is_empty() {
                return Ok(());
            }
            let off = self.unit.clone();
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"unexpected argument '", &off, b"'"]),
            ));
        }
        if self.args.len() < total {
            return Ok(());
        }
        let off = self.args[total - 1].clone();
        Err(self.refuse(
            1,
            b"ERR_INVALID_ARGUMENT",
            &q_join(&[b"unexpected argument '", &off, b"'"]),
        ))
    }

    pub fn pv(&self, k: &[u8]) -> Option<Vec<u8>> {
        self.payload.get(k).cloned()
    }
    pub fn has(&self, k: &[u8]) -> bool {
        self.payload.contains_key(k)
    }

    /// A payload list (`<key>.count` and `<key>.N`), None when the count is absent.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the count is not digits or an element the count names is absent.
    pub fn plist(&self, k: &[u8]) -> Result<Option<Vec<Vec<u8>>>, Fail> {
        let Some(c) = self.pv(&q_join(&[k, b".count"])) else {
            return Ok(None);
        };
        if c.is_empty() || !c.iter().all(u8::is_ascii_digit) {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"malformed list count ", k, b".count"]),
            ));
        }
        let n: usize = String::from_utf8_lossy(&c).parse().unwrap_or(0);
        let mut v = Vec::new();
        for i in 1..=n {
            match self.pv(&q_join(&[k, b".", i.to_string().as_bytes()])) {
                Some(x) => v.push(x),
                None => {
                    return Err(self.refuse(
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        &q_join(&[
                            b"the list ",
                            k,
                            b" lacks element ",
                            i.to_string().as_bytes(),
                        ]),
                    ))
                }
            }
        }
        Ok(Some(v))
    }

    pub(crate) fn recs_refs(&self, k: &[u8]) -> Result<Vec<Vec<u8>>, Fail> {
        let v = self.plist(k)?.unwrap_or_default();
        for x in &v {
            self.oneline(&q_join(&[k, b" element"]), x)?;
        }
        Ok(v)
    }

    pub(crate) fn oneline(&self, name: &[u8], v: &[u8]) -> Result<(), Fail> {
        if v.contains(&b'\n') {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[name, b" takes one line"]),
            ));
        }
        if v.contains(&b'\r') {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[name, b" holds a carriage return"]),
            ));
        }
        Ok(())
    }

    pub(crate) fn nocr(&self, name: &[u8], v: Option<&[u8]>) -> Result<(), Fail> {
        if v.is_some_and(|v| v.contains(&b'\r')) {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[name, b" holds a carriage return"]),
            ));
        }
        Ok(())
    }

    pub(crate) fn need(&self, k: &[u8]) -> Result<Vec<u8>, Fail> {
        self.pv(k).ok_or_else(|| {
            self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"missing payload key ", k]),
            )
        })
    }

    pub fn state_of(&self, u: &[u8]) -> State {
        State::from_art(self.arts.get(&key(u, b"state")).unwrap_or_else(|| empty()))
    }

    pub fn art(&self, u: &[u8], part: &[u8]) -> &Art {
        self.arts.get(&key(u, part)).unwrap_or_else(|| empty())
    }

    pub(crate) fn ensure_art(&mut self, u: &[u8], part: &[u8], block: Option<BlockKind>) {
        self.arts
            .entry(key(u, part))
            .or_insert_with(|| Art::value(true, b"", block));
    }

    pub(crate) fn put_art(
        &mut self,
        u: &[u8],
        part: &[u8],
        block: Option<BlockKind>,
        bytes: &[u8],
    ) {
        self.arts
            .insert(key(u, part), Art::value(true, bytes, block));
    }

    pub(crate) fn not_closed(&self, u: &[u8]) -> Result<(), Fail> {
        let st = self.state_of(u);
        if st.status == b"CLOSED" {
            return Err(self.refuse(
                1,
                b"ERR_UNIT_CLOSED",
                &q_join(&[b"unit '", u, b"' is CLOSED; a closed unit takes no writes"]),
            ));
        }
        Ok(())
    }

    // ---- fetch ----
    pub(crate) fn get_value(&mut self, skey: &[u8]) -> Result<Option<Vec<u8>>, Fail> {
        match self.store.get(skey) {
            Ok(v) => Ok(v),
            Err(f) => Err(self.store_fail(
                f,
                b"store.get",
                b"the storage layer read failed (ERR_STORAGE_READ)",
            )),
        }
    }

    pub(crate) fn add_key(
        &mut self,
        u: &[u8],
        part: &[u8],
        skey: &[u8],
        block: Option<BlockKind>,
    ) -> Result<bool, Fail> {
        match self.get_value(skey)? {
            Some(v) => {
                self.arts.insert(key(u, part), Art::value(true, &v, block));
                Ok(true)
            }
            None => Ok(false),
        }
    }

    pub(crate) fn fetch_exact(&mut self, u: &[u8], parts: &[Vec<u8>]) -> Result<(), Fail> {
        if parts.is_empty() {
            return Ok(());
        }
        let keys: Vec<Vec<u8>> = parts.iter().map(|p| q_join(&[u, b"/", p])).collect();
        let refs: Vec<&[u8]> = keys.iter().map(|k| k.as_slice()).collect();
        let vals = match self.store.get_many(&refs) {
            Ok(v) => v,
            Err(f) => {
                return Err(self.store_fail(
                    f,
                    b"store.get",
                    b"the storage layer read failed (ERR_STORAGE_READ)",
                ))
            }
        };
        for (i, v) in vals.into_iter().enumerate() {
            let Some(v) = v else { continue };
            let part = &parts[i];
            let block = match part.as_slice() {
                b"backlog" => Some(BlockKind::Backlog),
                b"knowledge" => Some(BlockKind::Knowledge),
                b"journal" => Some(BlockKind::Journal),
                _ => None,
            };
            self.arts.insert(key(u, part), Art::value(true, &v, block));
        }
        Ok(())
    }

    /// `all` takes every artifact, `lanes` discovers the lane folders alone, `lane:<l>` one lane.
    pub(crate) fn fetch_unit(
        &mut self,
        u: &[u8],
        parts: &[Vec<u8>],
        all: bool,
        lanes: bool,
        lane: Option<&[u8]>,
        required: u8,
    ) -> Result<(), Fail> {
        if !ident_valid(u) {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                &q_join(&[b"malformed unit '", u, b"'"]),
            ));
        }
        let have;
        if all || lanes || lane.is_some() {
            let keys = match self.store.list(&q_join(&[u, b"/"])) {
                Ok(k) => k,
                Err(f) => {
                    return Err(self.store_fail(
                        f,
                        b"store.list",
                        b"the storage layer list failed (ERR_STORAGE_READ)",
                    ))
                }
            };
            let mut found: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
            let mut lane_order: Vec<Vec<u8>> = Vec::new();
            let mut state = false;
            let uprefix = q_join(&[u, b"/"]);
            for sk in &keys {
                let Some(rel) = sk.strip_prefix(uprefix.as_slice()) else {
                    continue;
                };
                if rel == b"state" {
                    state = true;
                    found.push((b"state".to_vec(), sk.clone()));
                } else if matches!(rel, b"backlog" | b"knowledge" | b"journal") {
                    if all || parts.iter().any(|p| p == rel) {
                        found.push((rel.to_vec(), sk.clone()));
                    }
                } else if let Some(rest) = rel.strip_prefix(b"lanes/") {
                    let Some(sl) = rest.iter().position(|&c| c == b'/') else {
                        continue;
                    };
                    let (l, art) = (&rest[..sl], &rest[sl + 1..]);
                    if !matches!(art, b"recipe" | b"journal" | b"report") || !ident_valid(l) {
                        continue;
                    }
                    if !lane_order.iter().any(|x| x == l) {
                        lane_order.push(l.to_vec());
                    }
                    if all || lanes || lane == Some(l) {
                        found.push((q_join(&[b"lane/", l, b"/", art]), sk.clone()));
                    }
                }
            }
            if !state && required == 2 {
                return Err(self.refuse(
                    1,
                    b"ERR_ENTITY_NOT_FOUND",
                    &q_join(&[b"unit '", u, b"' not found"]),
                ));
            }
            for (p, sk) in found {
                let block = match p.as_slice() {
                    b"backlog" => Some(BlockKind::Backlog),
                    b"knowledge" => Some(BlockKind::Knowledge),
                    b"journal" => Some(BlockKind::Journal),
                    b"state" => None,
                    p if p.starts_with(b"lane/") && p.ends_with(b"/journal") => {
                        Some(BlockKind::LaneJournal)
                    }
                    _ => None,
                };
                self.add_key(u, &p, &sk, block)?;
            }
            if !state && required == 1 {
                return Err(self.refuse(
                    1,
                    b"ERR_ENTITY_NOT_FOUND",
                    &q_join(&[b"unit '", u, b"' not found"]),
                ));
            }
            have = state;
            for l in lane_order {
                self.lanes.push((u.to_vec(), l));
            }
        } else {
            let mut keys: Vec<Vec<u8>> = vec![q_join(&[u, b"/state"])];
            for p in parts {
                keys.push(q_join(&[u, b"/", p]));
            }
            let refs: Vec<&[u8]> = keys.iter().map(|k| k.as_slice()).collect();
            let vals = match self.store.get_many(&refs) {
                Ok(v) => v,
                Err(_) => {
                    let state = self.get_value(&keys[0])?;
                    if state.is_none() && required != 0 {
                        return Err(self.refuse(
                            1,
                            b"ERR_ENTITY_NOT_FOUND",
                            &q_join(&[b"unit '", u, b"' not found"]),
                        ));
                    }
                    if let Some(v) = &state {
                        self.arts
                            .insert(key(u, b"state"), Art::value(true, v, None));
                    }
                    for part in parts {
                        let Some(v) = self.get_value(&q_join(&[u, b"/", part]))? else {
                            continue;
                        };
                        let block = match part.as_slice() {
                            b"backlog" => Some(BlockKind::Backlog),
                            b"knowledge" => Some(BlockKind::Knowledge),
                            b"journal" => Some(BlockKind::Journal),
                            _ => None,
                        };
                        self.arts.insert(key(u, part), Art::value(true, &v, block));
                    }
                    if state.is_some() {
                        self.units.push(u.to_vec());
                    }
                    return Ok(());
                }
            };
            have = vals.first().is_some_and(|v| v.is_some());
            for (i, v) in vals.into_iter().enumerate() {
                let Some(v) = v else { continue };
                if i == 0 {
                    self.arts
                        .insert(key(u, b"state"), Art::value(true, &v, None));
                } else {
                    let part = &parts[i - 1];
                    let block = match part.as_slice() {
                        b"backlog" => Some(BlockKind::Backlog),
                        b"knowledge" => Some(BlockKind::Knowledge),
                        b"journal" => Some(BlockKind::Journal),
                        _ => None,
                    };
                    self.arts.insert(key(u, part), Art::value(true, &v, block));
                }
            }
            if !have && required != 0 {
                return Err(self.refuse(
                    1,
                    b"ERR_ENTITY_NOT_FOUND",
                    &q_join(&[b"unit '", u, b"' not found"]),
                ));
            }
        }
        if have {
            self.units.push(u.to_vec());
        }
        Ok(())
    }

    pub(crate) fn fetch_all(&mut self, with_journal: bool) -> Result<(), Fail> {
        let keys = match self.store.list(b"") {
            Ok(k) => k,
            Err(f) => {
                return Err(self.store_fail(
                    f,
                    b"store.list",
                    b"the storage layer list failed (ERR_STORAGE_READ)",
                ))
            }
        };
        let mut units: Vec<Vec<u8>> = Vec::new();
        for sk in keys {
            let Some(u) = sk.strip_suffix(b"/state") else {
                continue;
            };
            if u.contains(&b'/') || !ident_valid(u) {
                continue;
            }
            if !units.iter().any(|x| x.as_slice() == u) {
                units.push(u.to_vec());
            }
        }
        for u in &units {
            if let Some(v) = self.get_value(&q_join(&[u, b"/state"]))? {
                self.arts
                    .insert(key(u, b"state"), Art::value(true, &v, None));
                self.units.push(u.clone());
            }
        }
        if with_journal {
            for u in &units {
                if let Some(v) = self.get_value(&q_join(&[u, b"/journal"]))? {
                    self.arts.insert(
                        key(u, b"journal"),
                        Art::value(true, &v, Some(BlockKind::Journal)),
                    );
                }
            }
        }
        Ok(())
    }

    pub(crate) fn active_units(&self) -> Vec<Vec<u8>> {
        self.units
            .iter()
            .filter(|u| self.state_of(u).active())
            .cloned()
            .collect()
    }

    pub(crate) fn held(&mut self, u: &[u8]) -> Result<bool, Fail> {
        Ok(self.get_value(&q_join(&[u, b"/state"]))?.is_some())
    }

    // ---- stage and commit ----
    /// The run's stage folder, made when absent: the scratch root is fixed for the run, so the
    /// stage path is the function's answer, never a field the caller reopens and unwraps.
    pub(crate) fn stage_start(&mut self) -> Result<Vec<u8>, Fail> {
        let d = self.work.scratch()?;
        let s = q_join(&[&d, b"/stage"]);
        if !ctx_storage::sys::mkdir_p(&s) {
            return Err(self.refuse(2, b"ERR_STORAGE_WRITE", b"cannot stage the write"));
        }
        Ok(s)
    }

    pub(crate) fn stage_rel(part: &[u8]) -> Vec<u8> {
        match part.strip_prefix(b"lane/") {
            Some(rest) => q_join(&[b"lanes/", rest, b".md"]),
            None => q_join(&[part, b".md"]),
        }
    }

    pub(crate) fn stage_art(&mut self, u: &[u8], part: &[u8]) -> Result<(), Fail> {
        let n = self.staged.len() + 1;
        let stage = self.stage_start()?;
        let src = q_join(&[&stage, b"/", n.to_string().as_bytes()]);
        let bytes = self.art(u, part).bytes();
        std::fs::write(ctx_storage::sys::path_of(&src), &bytes)
            .map_err(|_| self.refuse(2, b"ERR_STORAGE_WRITE", b"cannot write the staged value"))?;
        self.staged.push((
            n.to_string().into_bytes(),
            Self::stage_rel(part),
            u.to_vec(),
        ));
        Ok(())
    }

    pub(crate) fn stage_doc(&mut self, rel: &[u8], doc: &[u8]) -> Result<(), Fail> {
        let stage = self.stage_start()?;
        let src = q_join(&[&stage, b"/doc"]);
        std::fs::write(ctx_storage::sys::path_of(&src), doc).map_err(|_| {
            self.refuse(2, b"ERR_STORAGE_WRITE", b"cannot write the staged document")
        })?;
        self.staged
            .push((b"doc".to_vec(), rel.to_vec(), Vec::new()));
        Ok(())
    }

    pub(crate) fn commit(&mut self) -> Result<(), Fail> {
        if self.staged.is_empty() {
            return Ok(());
        }
        let stage = self.stage_start()?;
        let mut batch = Vec::new();
        for (name, rel, u) in &self.staged {
            let src = q_join(&[&stage, b"/", name]);
            let bytes = std::fs::read(ctx_storage::sys::path_of(&src)).map_err(|_| {
                self.refuse(
                    2,
                    b"ERR_STORAGE_WRITE",
                    &q_join(&[b"the staged write of ", rel, b" is missing"]),
                )
            })?;
            let unit = if u.is_empty() { &self.unit } else { u };
            let rel_no_md = rel.strip_suffix(b".md").unwrap_or(rel);
            let k = q_join(&[unit, b"/", rel_no_md]);
            batch.extend_from_slice(b"action=put\n");
            batch.extend_from_slice(&q_join(&[b"key=", &escape(&k), b"\n"]));
            batch.extend_from_slice(&q_join(&[b"value_b64=", &b64(&bytes), b"\n"]));
        }
        if let Err(f) = self.store.batch(&batch) {
            return Err(self.store_fail(
                f,
                b"store.batch",
                b"the storage layer batch failed (ERR_STORAGE_WRITE)",
            ));
        }
        self.staged.clear();
        Ok(())
    }

    // ---- the line edits ----
    pub(crate) fn splice(art: &mut Art, a: usize, b: usize, text: &[u8]) {
        art.present = true;
        let pieces: Vec<Vec<u8>> = crate::text::split_text(text)
            .into_iter()
            .map(|x| x.to_vec())
            .collect();
        let start = a.saturating_sub(1).min(art.lines.len());
        let after = b.min(art.lines.len());
        let mut out: Vec<crate::text::Line> = Vec::with_capacity(art.lines.len() + pieces.len());
        out.extend_from_slice(&art.lines[..start]);
        for p in pieces {
            out.push(crate::text::Line { body: p, cr: false });
        }
        out.extend_from_slice(&art.lines[after..]);
        art.lines = out;
    }

    pub(crate) fn append(
        &mut self,
        u: &[u8],
        part: &[u8],
        block: BlockKind,
        text: &[u8],
        is_anchor: bool,
    ) -> Result<(), Fail> {
        self.ensure_art(u, part, Some(block));
        let k = key(u, part);
        let Some(art) = self.arts.get_mut(&k) else {
            return Err(self.refuse(
                2,
                b"ERR_STORAGE_WRITE",
                &q_join(&[b"the ", part, b" artifact is not loaded"]),
            ));
        };
        while art.lines.last().is_some_and(|l| l.body.is_empty()) {
            art.lines.pop();
        }
        if !art.lines.is_empty() && !is_anchor {
            art.lines.push(crate::text::Line {
                body: Vec::new(),
                cr: false,
            });
        }
        let at = art.lines.len() + 1;
        Self::splice(art, at, at - 1, text);
        art.eofnl = true;
        let bytes = art.bytes();
        self.put_art(u, part, Some(block), &bytes);
        Ok(())
    }

    pub(crate) fn rewrite_item(&mut self, u: &[u8], part: &[u8], block: BlockKind, i: usize) {
        let k = key(u, part);
        let Some(art) = self.arts.get_mut(&k) else {
            return;
        };
        let text = item_text(&art.items[i], next_kind(art, i));
        let a = art.items[i].head_line;
        let b = art.items[i].end_line;
        let last = i + 1 == art.items.len();
        Self::splice(art, a, b, &text);
        if last {
            art.eofnl = true;
        }
        let bytes = art.bytes();
        self.put_art(u, part, Some(block), &bytes);
    }

    pub(crate) fn drop_item(&mut self, u: &[u8], part: &[u8], block: BlockKind, i: usize) {
        let k = key(u, part);
        let Some(art) = self.arts.get_mut(&k) else {
            return;
        };
        let a = art.items[i].head_line;
        let b = art.items[i].end_line;
        Self::splice(art, a, b, b"");
        while art.lines.last().is_some_and(|l| l.body.is_empty()) {
            art.lines.pop();
        }
        let bytes = art.bytes();
        self.put_art(u, part, Some(block), &bytes);
    }

    pub(crate) fn lock_unit(&mut self, u: &[u8]) -> Result<(), Fail> {
        match self.work.lock(u) {
            Ok(()) => Ok(()),
            Err(f) => {
                let msg = f
                    .stderr
                    .strip_prefix(b"unit: error: ")
                    .unwrap_or(&f.stderr)
                    .to_vec();
                Err(Fail {
                    rc: f.rc,
                    stderr: q_join(&[self.label(), b": error: ", &msg]),
                })
            }
        }
    }

    pub(crate) fn st_write(&mut self, u: &[u8], st: &State) {
        let k = key(u, b"state");
        if let Some(art) = self.arts.get_mut(&k) {
            let text = st.text();
            Self::splice(art, 1, art.lines.len(), &text);
            art.eofnl = true;
        } else {
            self.put_art(u, b"state", None, &st.text());
        }
        let bytes = self.art(u, b"state").bytes();
        self.put_art(u, b"state", None, &bytes);
    }

    pub(crate) fn gen_slug(&self, u: &[u8], part: &[u8], base: &[u8]) -> Vec<u8> {
        let mut s = base.to_vec();
        loop {
            let held = self.art(u, part).held(&s).is_some();
            if !held {
                return s;
            }
            s.extend_from_slice(b"-1");
        }
    }

    pub(crate) fn want_anchor(&self, u: &[u8]) -> Result<(), Fail> {
        self.want_anchor_impl(u, false)
    }

    pub(crate) fn want_anchor_named(&self, u: &[u8]) -> Result<(), Fail> {
        self.want_anchor_impl(u, true)
    }

    fn want_anchor_impl(&self, u: &[u8], named: bool) -> Result<(), Fail> {
        let st = self.state_of(u);
        let ok = st.anchor.first() == Some(&b'A')
            && st.anchor.len() > 1
            && st.anchor[1..].iter().all(u8::is_ascii_digit)
            && st.has_anchor_line;
        if !ok {
            let prefix = if named {
                q_join(&[b"unit '", u, b"': "])
            } else {
                Vec::new()
            };
            return Err(self.refuse(
                2,
                b"ERR_STORAGE_CORRUPT",
                &q_join(&[
                    &prefix,
                    b"the state's current_anchor '",
                    &st.anchor,
                    b"' is not A<N>",
                ]),
            ));
        }
        Ok(())
    }

    pub(crate) fn add_entry(&mut self, u: &[u8], it: &Item) -> Result<(), Fail> {
        let text = item_text(it, None);
        self.append(u, b"journal", BlockKind::Journal, &text, false)
    }

    pub(crate) fn receipt(
        &mut self,
        u: &[u8],
        what: &[u8],
        base: &[u8],
        closers: &[Closer],
    ) -> Result<usize, Fail> {
        self.want_anchor(u)?;
        let anchor = self.state_of(u).anchor;
        let slug = self.gen_slug(u, b"journal", base);
        let it = Item {
            kind: Some(Kind::Entry),
            slug: Some(slug),
            anchor: Some(anchor),
            what: Some(what.to_vec()),
            thread: Some(b"none".to_vec()),
            closers: closers.to_vec(),
            ..Default::default()
        };
        self.add_entry(u, &it)?;
        Ok(self.art(u, b"journal").items.len())
    }

    pub(crate) fn state_refs_list(&self, u: &[u8]) -> Vec<Vec<u8>> {
        self.state_of(u).ref_sessions.unwrap_or_default()
    }

    /// The retired short owners and the one full address shape, as the storage library's
    /// lib_ref_ok and the data script's u_refs_check read them.
    pub(crate) fn refs_check(&self, refs: &[Vec<u8>]) -> Result<(), Fail> {
        for r in refs {
            let short = [
                &b"journal#"[..],
                b"knowledge#",
                b"backlog#",
                b"lane#",
                b"task#",
                b"finding#",
                b"entry#",
                b"journal.md#",
                b"knowledge.md#",
                b"backlog.md#",
            ];
            if short.iter().any(|p| r.starts_with(p)) {
                return Err(self.refuse(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &q_join(&[
                        b"malformed ref '",
                        &escape(r),
                        b"': a reference is a full address <owner>#<path>",
                    ]),
                ));
            }
            if !ref_shape_ok(r) {
                return Err(self.refuse(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &q_join(&[b"malformed ref '", &escape(r), b"': a reference is <owner>#<path>, one token without blanks, control characters, or double quotes"]),
                ));
            }
        }
        Ok(())
    }

    /// The REFS block items of a lane recipe: the first token of each indented line under a
    /// column-0 REFS :: head.
    pub(crate) fn recipe_refs_check(&self, doc: &[u8]) -> Result<(), Fail> {
        let mut refs = Vec::new();
        let mut in_refs = false;
        for line in doc.split(|&c| c == b'\n') {
            if line.first().is_some_and(|&c| c != b' ' && c != b'\t') {
                in_refs = line.starts_with(b"REFS")
                    && line
                        .iter()
                        .skip(4)
                        .all(|&c| c == b' ' || c == b'\t' || c == b':');
                continue;
            }
            if in_refs && line.first().is_some_and(|&c| c == b' ' || c == b'\t') {
                let w = trimb_start(line);
                let end = w
                    .iter()
                    .position(|&c| c == b' ' || c == b'\t')
                    .unwrap_or(w.len());
                if end > 0 {
                    refs.push(w[..end].to_vec());
                }
            }
        }
        self.refs_check(&refs)
    }
    /// Answer one record function: its argument checks, then the operation and its commit.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] with the refusal line and exit code of any check, read or write the
    /// function refuses; the stderr bytes are the caller's contract.
    pub fn dispatch(&mut self) -> Result<Vec<u8>, Fail> {
        let f = self.fn_name.clone();
        let at_most = match f.as_slice() {
            b"session.list" => Some(0),
            b"session.create" | b"session.active" | b"session.load" | b"session.board"
            | b"session.audit" | b"session.stamp" | b"session.objective" | b"session.close"
            | b"session.reopen" | b"session.units" | b"entry.record" => Some(1),
            b"task.add" | b"task.update" | b"task.start" | b"task.complete" | b"task.reopen"
            | b"task.drop" | b"task.get" | b"task.list" | b"entry.get" | b"entry.closure"
            | b"finding.add" | b"finding.update" | b"finding.drop" | b"finding.get"
            | b"finding.list" | b"lane.record" | b"lane.write_report" => Some(2),
            b"finding.supersede" | b"lane.create" | b"lane.get" => Some(3),
            b"session.refs" => Some(99),
            _ => None,
        };
        if let Some(n) = at_most {
            self.args_at_most(n)?;
        }
        // u_want_unit, then the function's own required argument, as the shell's dispatch read
        // them before any storage call
        if NEEDS_UNIT.contains(&f.as_slice()) && self.unit.is_empty() {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"missing the unit"));
        }
        let required: Option<&'static [u8]> = match f.as_slice() {
            b"task.add" | b"task.update" | b"task.start" | b"task.complete" | b"task.reopen"
            | b"task.drop" | b"task.get" | b"task.list" => Some(b"missing the task slug"),
            b"entry.get" | b"entry.closure" => Some(b"missing the entry slug"),
            b"finding.add" | b"finding.update" | b"finding.drop" | b"finding.get"
            | b"finding.list" => Some(b"missing the finding NAME"),
            b"lane.create" | b"lane.record" | b"lane.write_report" | b"lane.get" => {
                Some(b"missing the lane")
            }
            _ => None,
        };
        if let Some(msg) = required {
            if self.args.first().is_none_or(|a| a.is_empty()) {
                return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", msg));
            }
        }
        if f.as_slice() == b"finding.supersede"
            && (self.args.len() < 2 || self.args.iter().any(|a| a.is_empty()))
        {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                b"finding.supersede takes the unit, OLD, and NEW",
            ));
        }
        match f.as_slice() {
            b"session.create" => self.f_session_create(),
            b"session.list" => self.f_session_list(),
            b"session.active" => self.f_session_active(),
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
            b"unit.sweep" => self.f_sweep(),
            _ => Err(self.refuse(
                2,
                b"ERR_CAPABILITY_UNSUPPORTED",
                &q_join(&[b"unknown function '", &f, b"'"]),
            )),
        }
    }
}

fn trimb_start(s: &[u8]) -> &[u8] {
    let mut i = 0;
    while i < s.len() && (s[i] == b' ' || s[i] == b'\t') {
        i += 1;
    }
    &s[i..]
}

/// The full address shape: an owner of lowercase letters, digits, dot, underscore, and dash
/// starting with a letter or digit, a non-empty path, and one token without blanks, control
/// characters, double quotes, or the Unicode blanks the library lists.
pub fn ref_shape_ok(r: &[u8]) -> bool {
    if r.iter().any(|&c| c <= 0x20 || c == 0x7f || c == b'"') {
        return false;
    }
    const BLANKS: &[&[u8]] = &[
        b"\xc2\x85",
        b"\xc2\xa0",
        b"\xe1\x9a\x80",
        b"\xe2\x80\x80",
        b"\xe2\x80\x81",
        b"\xe2\x80\x82",
        b"\xe2\x80\x83",
        b"\xe2\x80\x84",
        b"\xe2\x80\x85",
        b"\xe2\x80\x86",
        b"\xe2\x80\x87",
        b"\xe2\x80\x88",
        b"\xe2\x80\x89",
        b"\xe2\x80\x8a",
        b"\xe2\x80\xa8",
        b"\xe2\x80\xa9",
        b"\xe2\x80\xaf",
        b"\xe2\x81\x9f",
        b"\xe3\x80\x80",
    ];
    for b in BLANKS {
        if r.windows(b.len()).any(|w| w == *b) {
            return false;
        }
    }
    let Some(h) = r.iter().position(|&c| c == b'#') else {
        return false;
    };
    if h == 0 || h + 1 >= r.len() {
        return false;
    }
    let owner = &r[..h];
    owner
        .first()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && owner.iter().all(|&c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-')
        })
}
impl Engine {
    /// Fetch a unit's artifacts for a caller outside the operation set.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the unit read refuses or its state cannot be read.
    pub fn fetch_unit_public(&mut self, u: &[u8], all: bool) -> Result<(), Fail> {
        self.fetch_unit(u, &[], all, false, None, 2)
    }
}

pub(crate) fn find_bytes(hay: &[u8], needle: &[u8]) -> Option<usize> {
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
