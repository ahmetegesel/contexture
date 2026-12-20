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
    done, esc, q, state, stdin_lines, tmp_dir, unescape, Drv, EXISTS, INVALID, NOT_FOUND, READ,
    WRITE,
};
use ctx_storage::keyrule::{reserved, FoldSet};
use ctx_storage::sys::{dirname, is_dir, is_file, is_link, path_of, searchable};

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

impl Drv {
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

pub(crate) fn batch(d: &mut Drv, a: &[Vec<u8>]) -> i32 {
    d.fname = b"store.batch".to_vec();
    if a.len() != 1 {
        d.refuse(1, INVALID, b"store.batch takes one argument, the namespace");
    }
    let ns = &a[0];
    d.store_data(b"store.batch", ns);
    let stage = {
        let base = tmp_dir(&d.ws);
        let mut made = None;
        for _ in 0..100 {
            let s = q(&[&base, b"/store-batch.", &ctx_storage::sys::temp_tail()]);
            let mut st = state();
            match ctx_storage::sys::mkdir_private(&s) {
                Ok(()) => {
                    st.stage = Some(s.clone());
                    made = Some(s);
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(_) => break,
            }
        }
        match made {
            Some(s) => s,
            None => d.refuse(2, WRITE, b"cannot create the batch staging folder"),
        }
    };
    let mut headed = false;
    let acts = parse(d, &stage, &mut headed);
    d.lock(b"");
    // every action's condition checked under the lock, before anything lands: a changed or a
    // present key refuses the batch whole
    for x in &acts {
        let Some(expect) = &x.expect else { continue };
        let op: &[u8] = if x.put { b"put" } else { b"delete" };
        let now = match super::write::current(d, &x.key) {
            Ok(Some(v)) => ctx_storage::sha256::hex(&v),
            Ok(None) => b"absent".to_vec(),
            Err(()) => d.batch_refuse(
                2,
                x.n,
                op,
                &x.key,
                READ,
                &q(&[b"cannot read key '", &x.key, b"' in namespace '", ns, b"'"]),
            ),
        };
        if expect == b"absent" {
            if now != b"absent" {
                d.batch_refuse(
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
            d.batch_refuse(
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
                d.twin_refuse(x.n, &x.key, &r);
            }
            fold.add(&x.key);
        } else if !fold.remove(&x.key) {
            d.batch_refuse(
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
                Err(1) => d.batch_refuse(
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
                ),
                Err(_) => d.batch_refuse(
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
                ),
            }
        }
    }
    commit(d, &acts, &stage, headed);
    {
        let mut st = state();
        super::cleanup(&mut st);
    }
    let o = q(&[
        b"{\"namespace\":\"",
        &esc(ns),
        b"\",\"actions\":",
        acts.len().to_string().as_bytes(),
        b"}\n",
    ]);
    d.answer(&o);
    done()
}

/// The log's header written into the stage, under the state lock so a signal's cleanup never
/// removes the stage while it lands.
fn head(d: &Drv, stage: &[u8]) -> bool {
    let h = undo::header(std::process::id().to_string().as_bytes(), &d.sd.ns, &d.ws);
    let _held = state();
    fs::write(path_of(&q(&[stage, b"/", undo::LOG])), h).is_ok()
}

/// The action payload from stdin, every action checked as it closes and each put's value
/// staged under the batch's folder, the log's header before the first value, so a stage
/// holding a value always names its namespace and its writer.
fn parse(d: &Drv, stage: &[u8], headed: &mut bool) -> Vec<Action> {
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
    let close = |acts: &mut Vec<Action>,
                 open: &mut bool,
                 op: &[u8],
                 key: &[u8],
                 val: &[u8],
                 expect: &[u8],
                 seen_key: bool,
                 seen_val: bool,
                 headed: &mut bool| {
        if !*open {
            return;
        }
        *open = false;
        let n = acts.len() + 1;
        if !seen_key || key.is_empty() {
            d.batch_refuse(1, n, op, b"?", INVALID, b"the action carries no key");
        }
        if op == b"put" {
            if !seen_val {
                d.batch_refuse(1, n, b"put", key, INVALID, b"a put carries no value");
            }
            let Some(v) = decode(val) else {
                d.batch_refuse(1, n, b"put", key, INVALID, b"malformed base64 value")
            };
            let path = q(&[stage, b"/val.", n.to_string().as_bytes()]);
            *headed = *headed || head(d, stage);
            // under the state lock, so a signal's cleanup never removes the stage while a value
            // lands in it
            let staged = *headed && {
                let _held = state();
                fs::write(path_of(&path), &v).is_ok()
            };
            if !staged {
                let _ = ctx_storage::sys::remove_file(&path);
                d.batch_refuse(2, n, b"put", key, WRITE, b"cannot stage the value");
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
                d.batch_refuse(1, n, b"delete", key, INVALID, b"a delete carries no value");
            }
            acts.push(Action {
                n,
                put: false,
                key: key.to_vec(),
                val: Vec::new(),
                expect: (!expect.is_empty()).then(|| expect.to_vec()),
            });
        }
    };
    for mut l in stdin_lines() {
        if l.last() == Some(&b'\r') {
            l.pop();
        }
        if l.is_empty() {
            continue;
        }
        if let Some(o) = l.strip_prefix(b"action=") {
            close(
                &mut acts, &mut open, &op, &key, &val, &expect, seen_key, seen_val, headed,
            );
            open = true;
            op = o.to_vec();
            if op != b"put" && op != b"delete" {
                d.batch_refuse(
                    1,
                    acts.len() + 1,
                    &op,
                    b"?",
                    INVALID,
                    &q(&[b"unknown action '", &op, b"' (put or delete)"]),
                );
            }
            key.clear();
            val.clear();
            expect.clear();
            seen_key = false;
            seen_val = false;
        } else if let Some(k) = l.strip_prefix(b"key=") {
            if !open {
                d.batch_refuse(
                    1,
                    1,
                    b"?",
                    b"?",
                    INVALID,
                    b"a payload line outside an action",
                );
            }
            if seen_key {
                d.batch_refuse(
                    1,
                    acts.len() + 1,
                    &op,
                    &or_q(&key),
                    INVALID,
                    b"duplicate payload line 'key='",
                );
            }
            seen_key = true;
            key = unescape(k);
            while key.last() == Some(&b'\n') {
                key.pop();
            }
        } else if let Some(f) = l.strip_prefix(b"if-match=") {
            if !open {
                d.batch_refuse(
                    1,
                    1,
                    b"?",
                    b"?",
                    INVALID,
                    b"a payload line outside an action",
                );
            }
            if !expect.is_empty() {
                d.batch_refuse(
                    1,
                    acts.len() + 1,
                    &op,
                    &or_q(&key),
                    INVALID,
                    b"duplicate payload line 'if-match='",
                );
            }
            if f.is_empty() {
                d.batch_refuse(
                    1,
                    acts.len() + 1,
                    &op,
                    &or_q(&key),
                    INVALID,
                    b"an empty if-match (name a fingerprint or absent)",
                );
            }
            expect = f.to_vec();
        } else if let Some(v) = l.strip_prefix(b"value_b64=") {
            if !open {
                d.batch_refuse(
                    1,
                    1,
                    b"?",
                    b"?",
                    INVALID,
                    b"a payload line outside an action",
                );
            }
            if seen_val {
                d.batch_refuse(
                    1,
                    acts.len() + 1,
                    &op,
                    &or_q(&key),
                    INVALID,
                    b"duplicate payload line 'value_b64='",
                );
            }
            seen_val = true;
            val = v.to_vec();
        } else {
            d.batch_refuse(
                1,
                acts.len() + 1,
                &or_q(&op),
                &or_q(&key),
                INVALID,
                &q(&[b"unknown payload line '", &l, b"'"]),
            );
        }
    }
    close(
        &mut acts, &mut open, &op, &key, &val, &expect, seen_key, seen_val, headed,
    );
    if acts.is_empty() {
        d.batch_refuse(1, 1, b"?", b"?", INVALID, b"the batch carries no actions");
    }
    acts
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
fn plan(d: &Drv, acts: &[Action]) -> Vec<Step> {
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
fn commit(d: &mut Drv, acts: &[Action], stage: &[u8], headed: bool) {
    let steps = plan(d, acts);
    let log = q(&[stage, b"/", undo::LOG]);
    let mut text = if headed {
        Vec::new()
    } else {
        undo::header(std::process::id().to_string().as_bytes(), &d.sd.ns, &d.ws)
    };
    for s in &steps {
        text.extend(undo::line(&s.rec));
    }
    let file = {
        let mut st = state();
        let f = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(path_of(&log))
            .and_then(|mut f| f.write_all(&text).map(|()| f));
        if f.is_ok() {
            let recs = steps.iter().map(|s| s.rec.clone()).collect();
            st.undo = Some(Log {
                stage: stage.to_vec(),
                ws: d.ws.clone(),
                roots: d.roots(),
                recs,
                mark: undo::LOG,
            });
        }
        f
    };
    let Ok(file) = file else {
        d.refuse(2, WRITE, b"cannot write the batch's undo log")
    };
    for s in &steps {
        let Some(b) = &s.rec.bak else { continue };
        let b = q(&[stage, b"/", b]);
        let kept = {
            let _held = state();
            fs::hard_link(path_of(&s.abs), path_of(&b)).is_ok()
                || ctx_storage::sys::copy_file(&s.abs, &b)
        };
        if !kept {
            d.batch_refuse(2, s.n, s.op(), &s.key, WRITE, &s.failed());
        }
    }
    ctx_storage::sys::sync_dir(stage);
    if file.sync_all().is_err() {
        d.refuse(2, WRITE, b"cannot write the batch's undo log");
    }
    drop(file);
    for s in &steps {
        let ok = {
            let _held = state();
            match s.rec.kind {
                b'd' => fs::create_dir(path_of(&s.abs)).is_ok() || is_dir(&s.abs),
                b'p' => ctx_storage::sys::move_entry(&s.src, &s.abs),
                _ => ctx_storage::sys::remove_file(&s.abs) && !is_file(&s.abs),
            }
        };
        if !ok {
            d.batch_refuse(2, s.n, s.op(), &s.key, WRITE, &s.failed());
        }
    }
    // the commit landed whole under the lock, so each folder's listing is read once for every put
    d.cache_listings();
    for x in acts.iter().filter(|x| x.put) {
        let path = d.path(&x.key);
        if let Some(f) = d.fold_twin(&x.key, &path) {
            d.batch_refuse(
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
            );
        }
    }
    d.drop_listings();
    let committed = {
        let mut st = state();
        let ok = ctx_storage::sys::replace(&log, &q(&[stage, b"/", undo::DONE])).is_ok();
        if let Some(l) = st.undo.as_mut().filter(|_| ok) {
            l.mark = undo::DONE;
        }
        ok
    };
    if !committed {
        d.refuse(2, WRITE, b"cannot write the batch's undo log");
    }
}

#[cfg(test)]
mod tests {
    use super::decode;
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    const START: &[u8] = b"\x1eFIXTURE_START\x1e\n";
    const END: &[u8] = b"\x1eFIXTURE_END\x1e\n";

    fn scratch(label: &str) -> PathBuf {
        let root = std::env::current_dir()
            .expect("the fixture test's working folder")
            .join("target")
            .join(format!("fixture-batch-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".contexture/tmp")).expect("the fixture test's scratch");
        std::fs::write(root.join(".contexture/config"), "record.format: 1\n")
            .expect("the fixture test's scratch");
        let data = root.join(".contexture/modules/notes/data");
        std::fs::create_dir_all(data.parent().expect("the data parent"))
            .expect("the fixture test's scratch");
        std::fs::write(data, "root: .contexture/notes\nkey: <id>\n")
            .expect("the fixture test's scratch");
        root
    }

    fn between(out: &[u8]) -> Vec<u8> {
        let Some(s) = out.windows(START.len()).position(|w| w == START) else {
            return out.to_vec();
        };
        let rest = &out[s + START.len()..];
        if let Some(e) = rest.windows(END.len()).position(|w| w == END) {
            rest[..e].to_vec()
        } else {
            rest.to_vec()
        }
    }

    /// The fixture batch entry in a child of this test binary, its stdin the batch wire.
    fn batch_child(root: &Path, stdin: &[u8]) -> (i32, String, String) {
        let argv0 = root
            .join(".contexture/extensions/storage/drivers/fixture/driver")
            .to_string_lossy()
            .into_owned();
        let mut child = Command::new(std::env::current_exe().expect("the test binary"))
            .args([
                "--exact",
                "driver::tests::fixture_child_helper",
                "--quiet",
                "--nocapture",
            ])
            .current_dir(root)
            .env("CTX_FIXTURE_CHILD_ARGS", "store.batch\nnotes")
            .env("CTX_FIXTURE_CHILD_ARGV0", argv0)
            .env(
                "CTX_CEILING_DIRECTORIES",
                root.to_string_lossy().into_owned(),
            )
            .env("TMPDIR", root.join(".contexture/tmp"))
            .env_remove("CTX_DIR")
            .env_remove("CTX_MODULE")
            .env_remove("CTX_STORE_WORKSPACE")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the fixture batch child");
        if let Some(mut input) = child.stdin.take() {
            let _ = input.write_all(stdin);
        }
        let out = child
            .wait_with_output()
            .expect("the fixture batch child's answer");
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&between(&out.stdout)).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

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

    #[test]
    fn condition_lines_refuse_their_bytes_and_a_conditioned_batch_lands() {
        let root = scratch("condition");
        let (rc, out, err) =
            batch_child(&root, b"if-match=0123\naction=put\nkey=k\nvalue_b64=YQo=\n");
        assert_eq!(rc, 1);
        assert_eq!(out, "");
        assert_eq!(
            err,
            "store.batch: error: action 1 (? '?'): a payload line outside an action (ERR_INVALID_ARGUMENT)\n"
        );
        let (rc, out, err) = batch_child(
            &root,
            b"action=put\nkey=k\nif-match=0123\nif-match=0123\nvalue_b64=YQo=\n",
        );
        assert_eq!(rc, 1);
        assert_eq!(out, "");
        assert_eq!(
            err,
            "store.batch: error: action 1 (put 'k'): duplicate payload line 'if-match=' (ERR_INVALID_ARGUMENT)\n"
        );
        let (rc, out, err) = batch_child(&root, b"action=put\nkey=k\nif-match=\nvalue_b64=YQo=\n");
        assert_eq!(rc, 1);
        assert_eq!(out, "");
        assert_eq!(
            err,
            "store.batch: error: action 1 (put 'k'): an empty if-match (name a fingerprint or absent) (ERR_INVALID_ARGUMENT)\n"
        );
        let (rc, out, err) = batch_child(
            &root,
            b"action=put\nkey=k\nif-match=absent\nvalue_b64=YQo=\n",
        );
        assert_eq!(rc, 0, "{err}");
        assert_eq!(out, "{\"namespace\":\"notes\",\"actions\":1}\n");
        assert_eq!(err, "");
        assert_eq!(
            std::fs::read(root.join(".contexture/fixture/.contexture/notes/k"))
                .expect("the landed key"),
            b"a\n"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
