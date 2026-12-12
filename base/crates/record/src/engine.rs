//! The record's operations: every function of the unit module's data script, answering from
//! the parsed model and staging a write's changed artifacts for one all or none store batch.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::model::{Art, BlockKind, State};
use crate::store::{Fail, Store, Work};
use crate::text::{b64, escape, q_join};

/// The functions that take a unit, u_want_unit's set.
const NEEDS_UNIT: &[&[u8]] = &[
    b"lane.create",
    b"lane.record",
    b"lane.write_report",
    b"lane.get",
    b"search.query",
];

pub(crate) fn key(unit: &[u8], part: &[u8]) -> Vec<u8> {
    q_join(&[unit, b"|", part])
}

/// The record's identifier rule, one definition in the pure core.
pub use ctx_core::contract::ident_valid;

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

    pub fn state_of(&self, u: &[u8]) -> State {
        State::from_art(self.arts.get(&key(u, b"state")).unwrap_or_else(|| empty()))
    }

    pub fn art(&self, u: &[u8], part: &[u8]) -> &Art {
        self.arts.get(&key(u, part)).unwrap_or_else(|| empty())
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

    /// Answer one record function: its argument checks, then the operation and its commit.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] with the refusal line and exit code of any check, read or write the
    /// function refuses; the stderr bytes are the caller's contract.
    pub fn dispatch(&mut self) -> Result<Vec<u8>, Fail> {
        let f = self.fn_name.clone();
        let at_most = match f.as_slice() {
            b"lane.write_report" => Some(2),
            b"lane.get" => Some(3),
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
            b"lane.write_report" | b"lane.get" => Some(b"missing the lane"),
            _ => None,
        };
        if let Some(msg) = required {
            if self.args.first().is_none_or(|a| a.is_empty()) {
                return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", msg));
            }
        }
        match f.as_slice() {
            b"lane.write_report" => self.f_lane_write_report(),
            b"lane.get" => self.f_lane_get(),
            b"search.query" => crate::search::run(self),
            _ => Err(self.refuse(
                2,
                b"ERR_CAPABILITY_UNSUPPORTED",
                &q_join(&[b"unknown function '", &f, b"'"]),
            )),
        }
    }
}

/// The full address shape, one definition in the pure core.
pub use ctx_core::contract::ref_shape_ok;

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
