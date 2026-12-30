//! store.batch: the action list read whole from the wire, validated under the namespace lock
//! against the live keys of the folders its keys touch, staged, and committed under one undo
//! log kept in its stage, so it lands whole or not at all, a crash mid commit included: the
//! next call of the namespace that writes or reads its data rolls a dead writer's batch back
//! from that log.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;

use super::undo::{self, Log, Rec};
use super::walk::{entries, px_key};
use super::{
    esc, q, stdin_lines, tmp_dir, unescape, Drv, End, StopPoint, EXISTS, INVALID, NOT_FOUND, READ,
    WRITE,
};
use crate::keyrule::{reserved, FoldSet};
use crate::sys::{dirname, is_dir, is_file, is_link, path_of, searchable};

struct Action {
    n: usize,
    put: bool,
    key: Vec<u8>,
    /// the staged value of a put
    val: Vec<u8>,
    /// the fingerprint the action was read at, or `absent` for a create only put
    expect: Option<Vec<u8>>,
}

/// The batch wire's value: RFC 4648 base64 with padding, nothing else; none when malformed.
fn decode(s: &[u8]) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(4) {
        return None;
    }
    let val = |c: u8| {
        super::read::B64
            .iter()
            .position(|&b| b == c)
            .map(|i| i as u32)
    };
    let mut o = Vec::with_capacity(s.len() / 4 * 3);
    let groups = s.len() / 4;
    for (g, c) in s.chunks(4).enumerate() {
        let last = g + 1 == groups;
        let pad = c.iter().rev().take_while(|&&b| b == b'=').count();
        if pad > 2 || (pad > 0 && !last) {
            return None;
        }
        let mut n = 0u32;
        for &b in &c[..4 - pad] {
            n = (n << 6) | val(b)?;
        }
        n <<= 6 * pad as u32;
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        if (pad == 2 && (n & 0xffff) != 0) || (pad == 1 && (n & 0xff) != 0) {
            return None;
        }
        o.extend_from_slice(&bytes[..3 - pad]);
    }
    Some(o)
}

impl Drv<'_> {
    /// The live keys the twin pass of a batch or a put needs, read from the entries of the
    /// folders on each written key's path alone (the root's and each folder's along the key's
    /// leading runs, one level each, in both roots), so a write never walks the namespace: where
    /// every run has one spelling only the live keys among them count; a run of two spellings
    /// has each of its stored folders walked whole; a stored folder whose name is a reserved
    /// segment adds the first key it holds. The pass answers as it would over every key.
    pub fn live_for(&self, keys: &[&[u8]]) -> Vec<Vec<u8>> {
        let mut ops: Vec<Vec<u8>> = vec![Vec::new()];
        let mut seen: HashSet<Vec<u8>> = HashSet::new();
        for k in keys {
            let s: Vec<&[u8]> = k.split(|&c| c == b'/').collect();
            let mut f: Vec<u8> = Vec::new();
            for seg in &s[..s.len() - 1] {
                f = if f.is_empty() {
                    seg.to_vec()
                } else {
                    q(&[&f, b"/", seg])
                };
                if seen.insert(f.clone()) {
                    ops.push(f.clone());
                }
            }
        }
        // (t, folder, name) entries listed one level under each op folder, folders and files
        let mut dl: Vec<(u8, Vec<u8>, Vec<u8>)> = Vec::new();
        let mut fl: Vec<(u8, Vec<u8>, Vec<u8>)> = Vec::new();
        let mut d: HashSet<(u8, Vec<u8>, Vec<u8>)> = HashSet::new();
        let mut roots = vec![(b'r', self.root_dir())];
        if !self.sd.fallback.is_empty() {
            roots.push((b'f', self.fallback_dir()));
        }
        for (t, root) in &roots {
            if !is_dir(root) || is_link(root) || !searchable(root) {
                continue;
            }
            let mut files = Vec::new();
            for op in &ops {
                let at = if op.is_empty() {
                    root.clone()
                } else {
                    q(&[root, b"/", op])
                };
                for (n, ft) in entries(&at) {
                    if ft.is_dir() {
                        d.insert((*t, op.clone(), n.clone()));
                        dl.push((*t, op.clone(), n));
                    } else if ft.is_file() {
                        files.push((*t, op.clone(), n));
                    }
                }
            }
            fl.extend(files);
        }
        let mut valid: HashMap<(u8, Vec<u8>), bool> = HashMap::new();
        let mut is_valid = |t: u8, p: &[u8]| -> bool {
            if p.is_empty() {
                return true;
            }
            if let Some(&v) = valid.get(&(t, p.to_vec())) {
                return v;
            }
            let mut f: Vec<u8> = Vec::new();
            let mut ok = true;
            for seg in p.split(|&c| c == b'/') {
                if !d.contains(&(t, f.clone(), seg.to_vec())) {
                    ok = false;
                    break;
                }
                f = if f.is_empty() {
                    seg.to_vec()
                } else {
                    q(&[&f, b"/", seg])
                };
            }
            valid.insert((t, p.to_vec()), ok);
            ok
        };
        let mut af: HashSet<Vec<u8>> = HashSet::new();
        let mut spell: HashMap<Vec<u8>, HashSet<Vec<u8>>> = HashMap::new();
        for k in keys {
            let mut r: Vec<u8> = Vec::new();
            for seg in k.split(|&c| c == b'/') {
                r = if r.is_empty() {
                    seg.to_vec()
                } else {
                    q(&[&r, b"/", seg])
                };
                let f = r.to_ascii_lowercase();
                af.insert(f.clone());
                spell.entry(f).or_default().insert(r.clone());
            }
        }
        let join = |p: &[u8], x: &[u8]| {
            if p.is_empty() {
                x.to_vec()
            } else {
                q(&[p, b"/", x])
            }
        };
        let mut c: Vec<(u8, Vec<u8>, Vec<u8>)> = Vec::new();
        for (t, p, x) in &dl {
            if !is_valid(*t, p) {
                continue;
            }
            let r = join(p, x);
            let f = r.to_ascii_lowercase();
            if !af.contains(&f) {
                continue;
            }
            spell.entry(f.clone()).or_default().insert(r.clone());
            c.push((*t, r, f));
        }
        let mut live: Vec<Vec<u8>> = Vec::new();
        for (t, p, x) in &fl {
            if !is_valid(*t, p) {
                continue;
            }
            let Some(k) = px_key(&join(p, x), &self.sd.suffix) else {
                continue;
            };
            let f = k.to_ascii_lowercase();
            if !af.contains(&f) {
                continue;
            }
            spell.entry(f).or_default().insert(k.clone());
            live.push(k);
        }
        let many = |f: &[u8]| spell.get(f).is_some_and(|s| s.len() > 1);
        let w: HashSet<(u8, Vec<u8>)> = c
            .iter()
            .filter(|(_, _, f)| many(f))
            .map(|(t, r, _)| (*t, r.clone()))
            .collect();
        let dir_of = |t: u8| {
            if t == b'r' {
                self.root_dir()
            } else {
                self.fallback_dir()
            }
        };
        for (t, r) in &w {
            let segs: Vec<&[u8]> = r.split(|&c| c == b'/').collect();
            let mut run: Vec<u8> = Vec::new();
            let mut top = true;
            for seg in &segs[..segs.len() - 1] {
                run = if run.is_empty() {
                    seg.to_vec()
                } else {
                    q(&[&run, b"/", seg])
                };
                if w.contains(&(*t, run.clone())) {
                    top = false;
                    break;
                }
            }
            if top {
                live.extend(self.list_root(&dir_of(*t), &q(&[r, b"/"]), false));
            }
        }
        for (t, r, f) in &c {
            if many(f) {
                continue;
            }
            let last = r.rsplit(|&c| c == b'/').next().unwrap_or(r);
            if reserved(last) {
                live.extend(self.list_root(&dir_of(*t), &q(&[r, b"/"]), true));
            }
        }
        live.sort();
        live.dedup();
        live
    }
}

pub(crate) fn batch(d: &mut Drv<'_>, a: &[Vec<u8>]) -> End {
    d.fname = b"store.batch".to_vec();
    if a.len() != 1 {
        return d.refuse(1, INVALID, b"store.batch takes one argument, the namespace");
    }
    let ns = &a[0];
    if let Err(e) = d.store_data(b"store.batch", ns) {
        return e;
    }
    let stage = {
        let base = tmp_dir(&d.ws, &d.fallback_tmp);
        d.ensure_hold();
        let mut made = None;
        for _ in 0..100 {
            let s = q(&[&base, b"/store-batch.", &d.nonce.tail()]);
            let key = crate::registry::identity(&s);
            if !crate::registry::claim_batch(&key, d.change) {
                continue;
            }
            let outcome = d.held.with(|st| match crate::sys::mkdir_private(&s) {
                Ok(()) => {
                    st.stage = Some(s.clone());
                    st.batch = Some(key.clone());
                    Ok(())
                }
                Err(e) => Err(e.kind()),
            });
            match outcome {
                Ok(()) => {
                    made = Some(s);
                    break;
                }
                Err(std::io::ErrorKind::AlreadyExists) => {
                    crate::registry::release_batch(&key);
                    continue;
                }
                Err(_) => {
                    crate::registry::release_batch(&key);
                    break;
                }
            }
        }
        match made {
            Some(s) => s,
            None => return d.refuse(2, WRITE, b"cannot create the batch staging folder"),
        }
    };
    let mut headed = false;
    let acts = match parse(d, &stage, &mut headed) {
        Ok(acts) => acts,
        Err(e) => return e,
    };
    if let Err(e) = d.lock(b"") {
        return e;
    }
    // every action's condition checked under the lock, before anything lands: a changed or a
    // present key refuses the batch whole
    for x in &acts {
        let Some(expect) = &x.expect else { continue };
        let op: &[u8] = if x.put { b"put" } else { b"delete" };
        let now = match super::write::current(d, &x.key) {
            Ok(Some(v)) => crate::sha256::hex(&v),
            Ok(None) => b"absent".to_vec(),
            Err(()) => {
                return d.batch_refuse(
                    2,
                    x.n,
                    op,
                    &x.key,
                    READ,
                    &q(&[b"cannot read key '", &x.key, b"' in namespace '", ns, b"'"]),
                );
            }
        };
        if expect == b"absent" {
            if now != b"absent" {
                return d.batch_refuse(
                    1,
                    x.n,
                    op,
                    &x.key,
                    EXISTS,
                    &q(&[
                        b"key '",
                        &x.key,
                        b"' already exists in namespace '",
                        ns,
                        b"'",
                    ]),
                );
            }
        } else if &now != expect {
            return d.batch_refuse(
                1,
                x.n,
                op,
                &x.key,
                "ERR_CONFLICT",
                &q(&[b"key '", &x.key, b"' changed since the read"]),
            );
        }
    }
    // the twin pass over the live keys, folded once, and the actions in order
    let keys: Vec<&[u8]> = acts.iter().map(|x| x.key.as_slice()).collect();
    let live = d.live_for(&keys);
    let mut fold = FoldSet::new(d.move_own());
    for k in &live {
        if !k.is_empty() {
            fold.add(k);
            fold.hold(k);
        }
    }
    for x in &acts {
        if x.put {
            if let Some(r) = fold.put(&x.key) {
                return d.twin_refuse(x.n, &x.key, &r);
            }
            fold.add(&x.key);
        } else if !fold.remove(&x.key) {
            return d.batch_refuse(
                1,
                x.n,
                b"delete",
                &x.key,
                NOT_FOUND,
                &q(&[
                    b"key '",
                    &x.key,
                    b"' not found in namespace '",
                    &d.sd.ns,
                    b"'",
                ]),
            );
        }
    }
    // each action's top key segment folder lifted from the fallback root, each checked once
    if !d.sd.fallback.is_empty() {
        let mut last: Option<&[u8]> = None;
        for x in &acts {
            let top = x.key.split(|&c| c == b'/').next().unwrap_or(&x.key);
            if last == Some(top) {
                continue;
            }
            last = Some(top);
            let op: &[u8] = if x.put { b"put" } else { b"delete" };
            match d.lift(top) {
                Ok(()) => {}
                Err(1) => {
                    return d.batch_refuse(
                        1,
                        x.n,
                        op,
                        &x.key,
                        EXISTS,
                        &q(&[
                            b"key prefix '",
                            top,
                            b"/' is held in both roots of namespace '",
                            ns,
                            b"'",
                        ]),
                    );
                }
                Err(_) => {
                    return d.batch_refuse(
                        2,
                        x.n,
                        op,
                        &x.key,
                        WRITE,
                        &q(&[
                            b"the move of key prefix '",
                            top,
                            b"/' in namespace '",
                            ns,
                            b"' failed",
                        ]),
                    );
                }
            }
        }
    }
    if let Err(e) = commit(d, &acts, &stage, headed) {
        return e;
    }
    d.settle();
    let o = q(&[
        b"{\"namespace\":\"",
        &esc(ns),
        b"\",\"actions\":",
        acts.len().to_string().as_bytes(),
        b"}\n",
    ]);
    if let Err(e) = d.answer(&o) {
        return e;
    }
    d.done()
}

/// The log's header written into the stage, under the state lock so a signal's cleanup never
/// removes the stage while it lands.
fn head(d: &Drv<'_>, stage: &[u8]) -> bool {
    let h = undo::header(&d.pid, &d.sd.ns, &d.ws);
    d.held
        .with(|_st| fs::write(path_of(&q(&[stage, b"/", undo::LOG])), h).is_ok())
}

/// The action payload from stdin, every action checked as it closes and each put's value
/// staged under the batch's folder, the log's header before the first value, so a stage
/// holding a value always names its namespace and its writer.
fn parse(d: &mut Drv<'_>, stage: &[u8], headed: &mut bool) -> Result<Vec<Action>, End> {
    let mut acts: Vec<Action> = Vec::new();
    let (mut open, mut op, mut key, mut val, mut expect) =
        (false, Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut seen_key, mut seen_val) = (false, false);
    let or_q = |s: &[u8]| {
        if s.is_empty() {
            b"?".to_vec()
        } else {
            s.to_vec()
        }
    };
    let close = |d: &mut Drv<'_>,
                 stage: &[u8],
                 acts: &mut Vec<Action>,
                 open: &mut bool,
                 op: &[u8],
                 key: &[u8],
                 val: &[u8],
                 expect: &[u8],
                 seen_key: bool,
                 seen_val: bool,
                 headed: &mut bool|
     -> Result<(), End> {
        if !*open {
            return Ok(());
        }
        *open = false;
        let n = acts.len() + 1;
        if !seen_key || key.is_empty() {
            return Err(d.batch_refuse(1, n, op, b"?", INVALID, b"the action carries no key"));
        }
        if op == b"put" {
            if !seen_val {
                return Err(d.batch_refuse(1, n, b"put", key, INVALID, b"a put carries no value"));
            }
            let Some(v) = decode(val) else {
                return Err(d.batch_refuse(1, n, b"put", key, INVALID, b"malformed base64 value"));
            };
            let path = q(&[stage, b"/val.", n.to_string().as_bytes()]);
            *headed = *headed || head(d, stage);
            // under the state lock, so a signal's cleanup never removes the stage while a value
            // lands in it
            let staged = *headed && d.held.with(|_st| fs::write(path_of(&path), &v).is_ok());
            if staged {
                stage_value_probe();
            }
            if !staged {
                let waits = d.waits;
                let _ = d.held.with(|_st| {
                    crate::sys::remove_file_with(&path, waits.sharing_budget, waits.sharing_cap)
                });
                return Err(d.batch_refuse(2, n, b"put", key, WRITE, b"cannot stage the value"));
            }
            acts.push(Action {
                n,
                put: true,
                key: key.to_vec(),
                val: path,
                expect: (!expect.is_empty()).then(|| expect.to_vec()),
            });
        } else {
            if seen_val {
                return Err(d.batch_refuse(
                    1,
                    n,
                    b"delete",
                    key,
                    INVALID,
                    b"a delete carries no value",
                ));
            }
            acts.push(Action {
                n,
                put: false,
                key: key.to_vec(),
                val: Vec::new(),
                expect: (!expect.is_empty()).then(|| expect.to_vec()),
            });
        }
        Ok(())
    };
    let lines = stdin_lines(&mut *d.input);
    for mut l in lines {
        if l.last() == Some(&b'\r') {
            l.pop();
        }
        if l.is_empty() {
            continue;
        }
        if let Some(o) = l.strip_prefix(b"action=") {
            close(
                d, stage, &mut acts, &mut open, &op, &key, &val, &expect, seen_key, seen_val,
                headed,
            )?;
            open = true;
            op = o.to_vec();
            if op != b"put" && op != b"delete" {
                return Err(d.batch_refuse(
                    1,
                    acts.len() + 1,
                    &op,
                    b"?",
                    INVALID,
                    &q(&[b"unknown action '", &op, b"' (put or delete)"]),
                ));
            }
            key.clear();
            val.clear();
            expect.clear();
            seen_key = false;
            seen_val = false;
        } else if let Some(k) = l.strip_prefix(b"key=") {
            if !open {
                return Err(d.batch_refuse(
                    1,
                    1,
                    b"?",
                    b"?",
                    INVALID,
                    b"a payload line outside an action",
                ));
            }
            if seen_key {
                return Err(d.batch_refuse(
                    1,
                    acts.len() + 1,
                    &op,
                    &or_q(&key),
                    INVALID,
                    b"duplicate payload line 'key='",
                ));
            }
            seen_key = true;
            key = unescape(k);
            while key.last() == Some(&b'\n') {
                key.pop();
            }
        } else if let Some(f) = l.strip_prefix(b"if-match=") {
            if !open {
                return Err(d.batch_refuse(
                    1,
                    1,
                    b"?",
                    b"?",
                    INVALID,
                    b"a payload line outside an action",
                ));
            }
            if !expect.is_empty() {
                return Err(d.batch_refuse(
                    1,
                    acts.len() + 1,
                    &op,
                    &or_q(&key),
                    INVALID,
                    b"duplicate payload line 'if-match='",
                ));
            }
            if f.is_empty() {
                return Err(d.batch_refuse(
                    1,
                    acts.len() + 1,
                    &op,
                    &or_q(&key),
                    INVALID,
                    b"an empty if-match (name a fingerprint or absent)",
                ));
            }
            expect = f.to_vec();
        } else if let Some(v) = l.strip_prefix(b"value_b64=") {
            if !open {
                return Err(d.batch_refuse(
                    1,
                    1,
                    b"?",
                    b"?",
                    INVALID,
                    b"a payload line outside an action",
                ));
            }
            if seen_val {
                return Err(d.batch_refuse(
                    1,
                    acts.len() + 1,
                    &op,
                    &or_q(&key),
                    INVALID,
                    b"duplicate payload line 'value_b64='",
                ));
            }
            seen_val = true;
            val = v.to_vec();
        } else {
            return Err(d.batch_refuse(
                1,
                acts.len() + 1,
                &or_q(&op),
                &or_q(&key),
                INVALID,
                &q(&[b"unknown payload line '", &l, b"'"]),
            ));
        }
    }
    close(
        d, stage, &mut acts, &mut open, &op, &key, &val, &expect, seen_key, seen_val, headed,
    )?;
    if acts.is_empty() {
        return Err(d.batch_refuse(1, 1, b"?", b"?", INVALID, b"the batch carries no actions"));
    }
    Ok(acts)
}

/// One commit act with its record: the path it acts on, the staged value a put moves there,
/// and the action a failure names.
struct Step {
    rec: Rec,
    abs: Vec<u8>,
    src: Vec<u8>,
    n: usize,
    put: bool,
    key: Vec<u8>,
}

impl Step {
    fn op(&self) -> &'static [u8] {
        if self.put {
            b"put"
        } else {
            b"delete"
        }
    }

    fn failed(&self) -> Vec<u8> {
        let what: &[u8] = if self.put { b"write" } else { b"remove" };
        q(&[b"the storage ", what, b" of key '", &self.key, b"' failed"])
    }
}

/// The commit's acts in action order, each with its record: every folder a put needs that does
/// not stand yet (parents first), each put, and each delete of a root's copy present when its
/// turn comes. Each path's file presence is followed through the action list from what the disk
/// holds, so the first act on a path that held a file backs it up and no later one needs to.
fn plan(d: &Drv<'_>, acts: &[Action]) -> Vec<Step> {
    let top = d.ws.len() + 1;
    let mut held: HashMap<Vec<u8>, bool> = HashMap::new();
    let mut made: HashSet<Vec<u8>> = HashSet::new();
    let mut nb = 0usize;
    let mut steps = Vec::new();
    for x in acts {
        let mut step = |kind: u8, first_had: bool, abs: Vec<u8>, src: Vec<u8>| {
            let bak = first_had.then(|| {
                nb += 1;
                q(&[b"bak.", nb.to_string().as_bytes()])
            });
            let path = abs.get(top..).unwrap_or_default().to_vec();
            steps.push(Step {
                rec: Rec { kind, bak, path },
                abs,
                src,
                n: x.n,
                put: x.put,
                key: x.key.clone(),
            });
        };
        if x.put {
            let p = d.path(&x.key);
            let mut need = Vec::new();
            let mut f = dirname(&p);
            while f.len() > top && !made.contains(&f) && !is_dir(&f) {
                need.push(f.clone());
                f = dirname(&f);
            }
            for f in need.into_iter().rev() {
                made.insert(f.clone());
                step(b'd', false, f, Vec::new());
            }
            let first = !held.contains_key(&p);
            let had = *held.entry(p.clone()).or_insert_with(|| is_file(&p));
            step(b'p', first && had, p.clone(), x.val.clone());
            held.insert(p, true);
        } else {
            let mut paths = vec![d.path(&x.key)];
            if !d.sd.fallback.is_empty() {
                paths.push(q(&[&d.fallback_dir(), b"/", &x.key, &d.sd.suffix]));
            }
            for p in paths {
                let first = !held.contains_key(&p);
                if !*held.entry(p.clone()).or_insert_with(|| is_file(&p)) {
                    continue;
                }
                step(b'x', first, p.clone(), Vec::new());
                held.insert(p, false);
            }
        }
    }
    steps
}

/// Every act applied in order under its undo log: the records written and, with every backup
/// they name, made durable before the first act (the stage folder synced, then the log fully);
/// a failure prints its action line and the cleanup rolls the acts taken back; the commit point
/// renames the log done.
fn commit(d: &mut Drv<'_>, acts: &[Action], stage: &[u8], headed: bool) -> Result<(), End> {
    let steps = plan(d, acts);
    let log = q(&[stage, b"/", undo::LOG]);
    let mut text = if headed {
        Vec::new()
    } else {
        undo::header(&d.pid, &d.sd.ns, &d.ws)
    };
    for s in &steps {
        text.extend(undo::line(&s.rec));
    }
    let ws = d.ws.clone();
    let roots = d.roots();
    let waits = d.waits;
    let file = d.held.with(|st| {
        let f = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(path_of(&log))
            .and_then(|mut f| f.write_all(&text).map(|()| f));
        if f.is_ok() {
            let recs = steps.iter().map(|s| s.rec.clone()).collect();
            st.undo = Some(Log {
                stage: stage.to_vec(),
                ws,
                roots,
                recs,
                mark: undo::LOG,
                waits,
            });
        }
        f
    });
    let Ok(file) = file else {
        return Err(d.refuse(2, WRITE, b"cannot write the batch's undo log"));
    };
    for s in &steps {
        let Some(b) = &s.rec.bak else { continue };
        let b = q(&[stage, b"/", b]);
        let kept = d.held.with(|_st| {
            fs::hard_link(path_of(&s.abs), path_of(&b)).is_ok() || crate::sys::copy_file(&s.abs, &b)
        });
        if !kept {
            return Err(d.batch_refuse(2, s.n, s.op(), &s.key, WRITE, &s.failed()));
        }
    }
    d.held.with(|_st| crate::sys::sync_dir(stage));
    if file.sync_all().is_err() {
        return Err(d.refuse(2, WRITE, b"cannot write the batch's undo log"));
    }
    drop(file);
    d.stop.hit(StopPoint::Staged, d.waits.test_stop_hold);
    for (i, s) in steps.iter().enumerate() {
        let ok = d.held.with(|_st| match s.rec.kind {
            b'd' => fs::create_dir(path_of(&s.abs)).is_ok() || is_dir(&s.abs),
            b'p' => {
                crate::sys::move_entry_with(&s.src, &s.abs, waits.sharing_budget, waits.sharing_cap)
            }
            _ => {
                crate::sys::remove_file_with(&s.abs, waits.sharing_budget, waits.sharing_cap)
                    && !is_file(&s.abs)
            }
        });
        if !ok {
            return Err(d.batch_refuse(2, s.n, s.op(), &s.key, WRITE, &s.failed()));
        }
        if steps.get(i + 1).is_none_or(|next| next.n != s.n) {
            d.stop
                .hit(StopPoint::BatchAction(s.n), d.waits.test_stop_hold);
        }
    }
    // the commit landed whole under the lock, so each folder's listing is read once for every put
    d.cache_listings();
    for x in acts.iter().filter(|x| x.put) {
        let path = d.path(&x.key);
        if let Some(f) = d.fold_twin(&x.key, &path) {
            return Err(d.batch_refuse(
                1,
                x.n,
                b"put",
                &x.key,
                EXISTS,
                &q(&[
                    b"key '",
                    &x.key,
                    b"' cannot be represented exactly beside '",
                    &f,
                    b"' under the filesystem's case folding; the two keys never coexist in namespace '",
                    &d.sd.ns,
                    b"'",
                ]),
            ));
        }
    }
    d.drop_listings();
    d.stop.hit(StopPoint::BeforeCommit, d.waits.test_stop_hold);
    let committed = d.held.with(|st| {
        let ok = crate::sys::replace_with(
            &log,
            &q(&[stage, b"/", undo::DONE]),
            waits.sharing_budget,
            waits.sharing_cap,
        )
        .is_ok();
        if let Some(l) = st.undo.as_mut().filter(|_| ok) {
            l.mark = undo::DONE;
        }
        ok
    });
    if !committed {
        return Err(d.refuse(2, WRITE, b"cannot write the batch's undo log"));
    }
    d.stop.hit(StopPoint::Committed, d.waits.test_stop_hold);
    Ok(())
}

#[cfg(test)]
fn stage_value_probe() {
    tests::STAGE_VALUE_PROBE.with(|cell| {
        if let Some(probe) = cell.borrow_mut().as_mut() {
            probe();
        }
    });
}

#[cfg(not(test))]
fn stage_value_probe() {}

#[cfg(test)]
mod tests {
    use super::decode;
    use crate::posix::{self, Call, Nonce, Sink, Waits, Workspace};
    use crate::registry::{self, Occupancy};
    use crate::stop::Stop;
    use crate::sys::{os_bytes, q};
    use std::cell::RefCell;
    use std::fs;
    use std::io::{Cursor, Read};
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::sync::mpsc;
    use std::sync::{Arc, Condvar, Mutex};
    use std::time::{Duration, Instant};

    type StageProbe = Box<dyn FnMut()>;

    thread_local! {
        pub(super) static STAGE_VALUE_PROBE: RefCell<Option<StageProbe>> =
            RefCell::new(None);
    }

    const EMPTY: Occupancy = Occupancy {
        driver_locks: 0,
        batches: 0,
        turns: 0,
        holds: 0,
    };

    #[test]
    fn strict_base64() {
        assert_eq!(decode(b""), Some(Vec::new()));
        assert_eq!(decode(b"QQ=="), Some(b"A".to_vec()));
        assert_eq!(decode(b"QUI="), Some(b"AB".to_vec()));
        assert_eq!(decode(b"QUJD"), Some(b"ABC".to_vec()));
        assert_eq!(decode(b"+/8="), Some(vec![0xfb, 0xff]));
        for bad in [
            &b"QQ"[..],
            b"QQ=",
            b"Q",
            b"***",
            b"QR==",
            b"QUK=",
            b"QQ==QQ==",
            b"Q===",
            b"====",
            b"QU JD",
            b"_-8=",
            b"QQ==x",
            b"=QQ=",
        ] {
            assert_eq!(decode(bad), None, "{:?}", String::from_utf8_lossy(bad));
        }
    }

    struct Gate {
        entered: bool,
        release: bool,
    }

    fn gate() -> Arc<(Mutex<Gate>, Condvar)> {
        Arc::new((
            Mutex::new(Gate {
                entered: false,
                release: false,
            }),
            Condvar::new(),
        ))
    }

    fn wait_entered(gate: &Arc<(Mutex<Gate>, Condvar)>) {
        let (lock, cv) = &**gate;
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        let deadline = Instant::now() + Duration::from_secs(10);
        while !g.entered {
            let left = deadline
                .checked_duration_since(Instant::now())
                .expect("the probe entered its point");
            let (next, _) = cv.wait_timeout(g, left).unwrap_or_else(|e| e.into_inner());
            g = next;
        }
    }

    fn release_gate(gate: &Arc<(Mutex<Gate>, Condvar)>) {
        let (lock, cv) = &**gate;
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        g.release = true;
        cv.notify_all();
    }

    fn fixed_time(_format: &str) -> Vec<u8> {
        b"20260101-000000".to_vec()
    }

    fn scratch(label: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("posix-batch-drain-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let c = root.join(".contexture");
        fs::create_dir_all(c.join("modules/notes")).expect("the module folder");
        fs::create_dir_all(c.join("notes")).expect("the notes root");
        fs::create_dir_all(c.join("tmp")).expect("the scratch folder");
        fs::write(c.join("config"), "record.format: 1\n").expect("the drawer config");
        fs::write(
            c.join("modules/notes/module"),
            "# summary: notes\n# data-format: 1\n",
        )
        .expect("the module manifest");
        fs::write(
            c.join("modules/notes/data"),
            "root: .contexture/notes\nkey: <id>\n",
        )
        .expect("the data file");
        root
    }

    fn short_waits() -> Waits {
        let mut waits = Waits::product();
        waits.lock = Duration::from_millis(500);
        waits.poll = Duration::from_millis(5);
        waits.grace = 2;
        waits.release_step = Duration::from_millis(1);
        waits.test_stop_hold = Duration::from_millis(80);
        waits
    }

    fn stages(root: &Path) -> Vec<String> {
        let mut out: Vec<String> = fs::read_dir(root.join(".contexture/tmp"))
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .filter(|n| n.starts_with("store-batch."))
                    .collect()
            })
            .unwrap_or_default();
        out.sort();
        out
    }

    fn clean_disk(root: &Path) -> bool {
        stages(root).is_empty()
            && !root.join(".contexture/tmp/locks/store-notes.lock").exists()
            && !root.join(".contexture/notes/k1").exists()
            && !root.join(".contexture/notes/k2").exists()
    }

    fn direct_batch(root: &Path, stop: Stop) -> posix::Answer {
        fn noop() {}
        let arm_fn: fn() = noop;
        let arm: &(dyn Fn() + Sync) = &arm_fn;
        let root_b = os_bytes(root.as_os_str());
        let ws = Workspace {
            root: root_b.clone(),
            drawer: q(&[&root_b, b"/.contexture"]),
            fallback_tmp: q(&[&root_b, b"/.contexture/tmp/contexture-drain"]),
            waits: short_waits(),
        };
        let argv: Vec<Vec<u8>> = vec![b"store.batch".to_vec(), b"notes".to_vec()];
        let wire = b"action=put\nkey=k1\nvalue_b64=YTE=\naction=put\nkey=k2\nvalue_b64=YTI=\n";
        let mut cursor = Cursor::new(wire.to_vec());
        posix::call(Call {
            workspace: Ok(ws),
            name: b"posix".to_vec(),
            place: Vec::new(),
            args: &argv,
            input: &mut cursor,
            help: false,
            move_token: Vec::new(),
            scratch_root: Vec::new(),
            stop,
            pid: b"4242".to_vec(),
            start_token: None,
            nonce: Nonce::fixed(23),
            local_time: fixed_time,
            arm: Some(arm),
            out: Sink::capture(),
            err: Sink::capture(),
        })
    }

    #[test]
    fn staged_values_drain_helper() {
        let Some(answer_path) = std::env::var_os("CTX_BATCH_STAGE_HELPER") else {
            return;
        };
        let seam = std::env::var("CTX_BATCH_STAGE_SEAM").unwrap_or_else(|_| "app".to_string());
        let root = scratch("helper");
        let g = gate();
        let (answer_tx, answer_rx) = mpsc::channel();
        let g_probe = Arc::clone(&g);
        let root_writer = root.clone();
        let writer = std::thread::spawn(move || {
            STAGE_VALUE_PROBE.with(|cell| {
                *cell.borrow_mut() = Some(Box::new(move || {
                    let (lock, cv) = &*g_probe;
                    let mut st = lock.lock().unwrap_or_else(|e| e.into_inner());
                    st.entered = true;
                    cv.notify_all();
                    let deadline = Instant::now() + Duration::from_secs(10);
                    while !st.release {
                        let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                            break;
                        };
                        let (next, _) =
                            cv.wait_timeout(st, left).unwrap_or_else(|e| e.into_inner());
                        st = next;
                    }
                }));
            });
            let answer = direct_batch(&root_writer, Stop::none());
            let _ = answer_tx.send(answer);
        });
        wait_entered(&g);
        let mut note: Option<(i32, bool, bool, bool)> = None;
        let seam_for_run = seam.clone();
        let run_exit = |exit: &mut dyn FnMut(i32)| {
            if seam_for_run == "shell" {
                registry::shell_on_signal_with(143, &mut *exit);
            } else {
                registry::drain_and_exit_with(143, &mut *exit);
            }
        };
        run_exit(&mut |code| {
            let locked = registry::is_locked();
            release_gate(&g);
            let deadline = Instant::now() + Duration::from_millis(150);
            let mut finished = false;
            loop {
                match answer_rx.try_recv() {
                    Ok(_) => {
                        finished = true;
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => {
                        if Instant::now() >= deadline {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(2));
                    }
                    Err(mpsc::TryRecvError::Disconnected) => break,
                }
            }
            let disk = clean_disk(&root);
            note = Some((code, locked, finished, disk));
        });
        let (code, locked, finished, disk) = note.expect("the seam ran");
        assert_eq!(code, 143, "{seam}: the seam receives the exit code");
        assert!(
            locked,
            "{seam}: the registry guard stays held through the seam"
        );
        assert!(
            !finished,
            "{seam}: the writer did not finish within 150 ms during the seam"
        );
        assert!(
            disk,
            "{seam}: the stage is removed and no lock stands at the seam"
        );
        let answer = answer_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the writer answers after the seam returns");
        writer.join().expect("the writer thread ends");
        assert_eq!(
            answer.rc,
            2,
            "{seam}: the resumed writer refuses on its removed stage: {:?}",
            String::from_utf8_lossy(&answer.stderr)
        );
        assert_eq!(
            answer.stderr,
            b"store.batch: error: action 2 (put 'k2'): cannot stage the value (ERR_STORAGE_WRITE)\n"
        );
        assert_eq!(
            registry::occupancy(),
            EMPTY,
            "{seam}: the process lists read empty after the seam returns"
        );
        assert!(
            clean_disk(&root),
            "{seam}: no stage or lock is left after the seam"
        );
        let _ = fs::remove_dir_all(&root);
        assert!(!root.exists(), "{seam}: the scratch is removed");
        fs::write(&answer_path, format!("ok seam={seam}\n")).expect("the answer file");
    }

    #[test]
    fn staged_values_drain_child_passes() {
        if std::env::var_os("CTX_BATCH_STAGE_HELPER").is_some() {
            return;
        }
        let exe = std::env::current_exe().expect("the test executable");
        for seam in ["app", "shell"] {
            let answer = std::env::temp_dir().join(format!(
                "posix-batch-drain-answer-{}-{seam}",
                std::process::id()
            ));
            let _ = fs::remove_file(&answer);
            let mut child = Command::new(&exe)
                .args([
                    "--exact",
                    "posix::batch::tests::staged_values_drain_helper",
                    "--quiet",
                    "--nocapture",
                ])
                .env("CTX_BATCH_STAGE_HELPER", &answer)
                .env("CTX_BATCH_STAGE_SEAM", seam)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .expect("the staged values helper child starts");
            let mut out = child.stdout.take().expect("the child stdout");
            let mut err = child.stderr.take().expect("the child stderr");
            let deadline = Instant::now() + Duration::from_secs(20);
            let status = loop {
                match child.try_wait().expect("the child status") {
                    Some(status) => break status,
                    None => {
                        if Instant::now() >= deadline {
                            let _ = child.kill();
                            let _ = child.wait();
                            panic!("the staged values helper child {seam} timed out");
                        }
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
            };
            let mut stdout = String::new();
            let mut stderr = String::new();
            let _ = out.read_to_string(&mut stdout);
            let _ = err.read_to_string(&mut stderr);
            assert!(
                status.success(),
                "the staged values helper child {seam} failed: {status:?}\n{stdout}\n{stderr}"
            );
            let got = fs::read_to_string(&answer).expect("the answer file");
            assert_eq!(got, format!("ok seam={seam}\n"));
            let _ = fs::remove_file(&answer);
        }
    }
}
