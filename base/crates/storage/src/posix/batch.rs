//! store.batch: the action list read whole from the wire, validated under the namespace lock
//! against the live keys of the folders its keys touch, staged, and committed under one undo
//! log, so it lands whole or not at all.

use std::collections::{HashMap, HashSet};
use std::fs;

use super::walk::{entries, px_key};
use super::write::prune;
use super::{done, esc, q, state, stdin_lines, tmp_dir, unescape, Drv, KeyBad, Undo, EXISTS, INVALID, NOT_FOUND, WRITE};
use crate::keyrule::{reserved, FoldSet};
use crate::sys::{dirname, is_dir, is_file, is_link, path_of, searchable};

struct Action {
    n: usize,
    put: bool,
    key: Vec<u8>,
    /// the staged value of a put
    val: Vec<u8>,
}

/// The batch wire's value: RFC 4648 base64 with padding, nothing else; none when malformed.
fn decode(s: &[u8]) -> Option<Vec<u8>> {
    if s.len() % 4 != 0 {
        return None;
    }
    let val = |c: u8| super::read::B64.iter().position(|&b| b == c).map(|i| i as u32);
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
    fn batch_key(&self, n: usize, op: &[u8], key: &[u8]) {
        match self.key_check(key) {
            Some(KeyBad::Malformed) => self.batch_refuse(1, n, op, key, INVALID, &q(&[b"malformed key '", key, b"'"])),
            Some(KeyBad::Pattern) => self.batch_refuse(
                1,
                n,
                op,
                key,
                INVALID,
                &q(&[b"key '", key, b"' does not match the namespace pattern '", &self.sd.keypat, b"'"]),
            ),
            None => {}
        }
    }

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
                f = if f.is_empty() { seg.to_vec() } else { q(&[&f, b"/", seg]) };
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
                let at = if op.is_empty() { root.clone() } else { q(&[root, b"/", op]) };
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
                f = if f.is_empty() { seg.to_vec() } else { q(&[&f, b"/", seg]) };
            }
            valid.insert((t, p.to_vec()), ok);
            ok
        };
        let mut af: HashSet<Vec<u8>> = HashSet::new();
        let mut spell: HashMap<Vec<u8>, HashSet<Vec<u8>>> = HashMap::new();
        for k in keys {
            let mut r: Vec<u8> = Vec::new();
            for seg in k.split(|&c| c == b'/') {
                r = if r.is_empty() { seg.to_vec() } else { q(&[&r, b"/", seg]) };
                let f = r.to_ascii_lowercase();
                af.insert(f.clone());
                spell.entry(f).or_default().insert(r.clone());
            }
        }
        let join = |p: &[u8], x: &[u8]| if p.is_empty() { x.to_vec() } else { q(&[p, b"/", x]) };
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
            let Some(k) = px_key(&join(p, x), &self.sd.suffix, &self.sd.keypat) else { continue };
            let f = k.to_ascii_lowercase();
            if !af.contains(&f) {
                continue;
            }
            spell.entry(f).or_default().insert(k.clone());
            live.push(k);
        }
        let many = |f: &[u8]| spell.get(f).is_some_and(|s| s.len() > 1);
        let w: HashSet<(u8, Vec<u8>)> = c.iter().filter(|(_, _, f)| many(f)).map(|(t, r, _)| (*t, r.clone())).collect();
        let dir_of = |t: u8| if t == b'r' { self.root_dir() } else { self.fallback_dir() };
        for (t, r) in &w {
            let segs: Vec<&[u8]> = r.split(|&c| c == b'/').collect();
            let mut run: Vec<u8> = Vec::new();
            let mut top = true;
            for seg in &segs[..segs.len() - 1] {
                run = if run.is_empty() { seg.to_vec() } else { q(&[&run, b"/", seg]) };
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
            let s = q(&[&base, b"/store-batch.", &crate::sys::temp_tail()]);
            let mut st = state();
            match crate::sys::mkdir_private(&s) {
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
    let acts = parse(d, &stage);
    d.lock(b"");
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
            d.batch_refuse(1, x.n, b"delete", &x.key, NOT_FOUND, &q(&[b"key '", &x.key, b"' not found in namespace '", &d.sd.ns, b"'"]));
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
                Err(1) => d.batch_refuse(1, x.n, op, &x.key, EXISTS, &q(&[b"key prefix '", top, b"/' is held in both roots of namespace '", ns, b"'"])),
                Err(_) => d.batch_refuse(2, x.n, op, &x.key, WRITE, &q(&[b"the move of key prefix '", top, b"/' in namespace '", ns, b"' failed"])),
            }
        }
    }
    commit(d, &acts, &stage);
    for x in acts.iter().filter(|x| !x.put) {
        let rel = q(&[&x.key, &d.sd.suffix]);
        prune(&d.root_dir(), &rel);
        if !d.sd.fallback.is_empty() {
            prune(&d.fallback_dir(), &rel);
        }
    }
    {
        let mut st = state();
        super::cleanup(&mut st);
    }
    let o = q(&[b"{\"namespace\":\"", &esc(ns), b"\",\"actions\":", acts.len().to_string().as_bytes(), b"}\n"]);
    d.answer(&o);
    done()
}

/// The action payload from stdin, every action checked as it closes and each put's value
/// staged under the batch's folder.
fn parse(d: &Drv, stage: &[u8]) -> Vec<Action> {
    let mut acts: Vec<Action> = Vec::new();
    let (mut open, mut op, mut key, mut val) = (false, Vec::new(), Vec::new(), Vec::new());
    let (mut seen_key, mut seen_val) = (false, false);
    let or_q = |s: &[u8]| if s.is_empty() { b"?".to_vec() } else { s.to_vec() };
    let close = |acts: &mut Vec<Action>, open: &mut bool, op: &[u8], key: &[u8], val: &[u8], seen_key: bool, seen_val: bool| {
        if !*open {
            return;
        }
        *open = false;
        let n = acts.len() + 1;
        if !seen_key || key.is_empty() {
            d.batch_refuse(1, n, op, b"?", INVALID, b"the action carries no key");
        }
        d.batch_key(n, op, key);
        if op == b"put" {
            if !seen_val {
                d.batch_refuse(1, n, b"put", key, INVALID, b"a put carries no value");
            }
            let Some(v) = decode(val) else { d.batch_refuse(1, n, b"put", key, INVALID, b"malformed base64 value") };
            let path = q(&[stage, b"/val.", n.to_string().as_bytes()]);
            // under the state lock, so a signal's cleanup never removes the stage while a value
            // lands in it
            let staged = {
                let _held = state();
                fs::write(path_of(&path), &v).is_ok()
            };
            if !staged {
                let _ = fs::remove_file(path_of(&path));
                d.batch_refuse(2, n, b"put", key, WRITE, b"cannot stage the value");
            }
            acts.push(Action { n, put: true, key: key.to_vec(), val: path });
        } else {
            if seen_val {
                d.batch_refuse(1, n, b"delete", key, INVALID, b"a delete carries no value");
            }
            acts.push(Action { n, put: false, key: key.to_vec(), val: Vec::new() });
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
            close(&mut acts, &mut open, &op, &key, &val, seen_key, seen_val);
            open = true;
            op = o.to_vec();
            if op != b"put" && op != b"delete" {
                d.batch_refuse(1, acts.len() + 1, &op, b"?", INVALID, &q(&[b"unknown action '", &op, b"' (put or delete)"]));
            }
            key.clear();
            val.clear();
            seen_key = false;
            seen_val = false;
        } else if let Some(k) = l.strip_prefix(b"key=") {
            if !open {
                d.batch_refuse(1, 1, b"?", b"?", INVALID, b"a payload line outside an action");
            }
            if seen_key {
                d.batch_refuse(1, acts.len() + 1, &op, &or_q(&key), INVALID, b"duplicate payload line 'key='");
            }
            seen_key = true;
            key = unescape(k);
            while key.last() == Some(&b'\n') {
                key.pop();
            }
        } else if let Some(v) = l.strip_prefix(b"value_b64=") {
            if !open {
                d.batch_refuse(1, 1, b"?", b"?", INVALID, b"a payload line outside an action");
            }
            if seen_val {
                d.batch_refuse(1, acts.len() + 1, &op, &or_q(&key), INVALID, b"duplicate payload line 'value_b64='");
            }
            seen_val = true;
            val = v.to_vec();
        } else {
            d.batch_refuse(1, acts.len() + 1, &or_q(&op), &or_q(&key), INVALID, &q(&[b"unknown payload line '", &l, b"'"]));
        }
    }
    close(&mut acts, &mut open, &op, &key, &val, seen_key, seen_val);
    if acts.is_empty() {
        d.batch_refuse(1, 1, b"?", b"?", INVALID, b"the batch carries no actions");
    }
    acts
}

/// One undo step noted and its change made as one act a signal never splits.
fn noted<F: FnOnce() -> bool>(step: Undo, act: F) -> bool {
    let mut st = state();
    if let Some(u) = st.undo.as_mut() {
        u.push(step);
    }
    act()
}

/// The folder made when absent, noted so a rollback removes it again.
fn stage_dir(p: &[u8]) -> bool {
    if is_dir(p) {
        return true;
    }
    let up = dirname(p);
    if up == p || !stage_dir(&up) {
        return false;
    }
    noted(Undo::Dir(p.to_vec()), || fs::create_dir(path_of(p)).is_ok() || is_dir(p))
}

/// A hard link of the file about to be replaced or removed, kept in the stage, a copy where the
/// link is refused: Ok(None) when the file was new. Made under the state lock, so a signal's
/// cleanup never removes the stage while a backup lands in it.
fn backup(p: &[u8], stage: &[u8], n: &mut usize) -> Result<Option<Vec<u8>>, ()> {
    if !is_file(p) {
        return Ok(None);
    }
    *n += 1;
    let b = q(&[stage, b"/bak.", n.to_string().as_bytes()]);
    let _held = state();
    if fs::hard_link(path_of(p), path_of(&b)).is_ok() || crate::sys::copy_file(p, &b) {
        Ok(Some(b))
    } else {
        Err(())
    }
}

/// Every action applied in order under one undo log; any failure prints its action line and
/// the cleanup rolls the earlier steps back.
fn commit(d: &mut Drv, acts: &[Action], stage: &[u8]) {
    state().undo = Some(Vec::new());
    let mut nb = 0usize;
    for x in acts {
        let path = d.path(&x.key);
        if x.put {
            let failed = q(&[b"the storage write of key '", &x.key, b"' failed"]);
            if !stage_dir(&dirname(&path)) {
                d.batch_refuse(2, x.n, b"put", &x.key, WRITE, &failed);
            }
            let Ok(b) = backup(&path, stage, &mut nb) else { d.batch_refuse(2, x.n, b"put", &x.key, WRITE, &failed) };
            if !noted(Undo::File(path.clone(), b), || crate::sys::move_entry(&x.val, &path)) {
                d.batch_refuse(2, x.n, b"put", &x.key, WRITE, &failed);
            }
        } else {
            let failed = q(&[b"the storage remove of key '", &x.key, b"' failed"]);
            let mut paths = vec![path];
            if !d.sd.fallback.is_empty() {
                paths.push(q(&[&d.fallback_dir(), b"/", &x.key, &d.sd.suffix]));
            }
            for p in paths {
                if !is_file(&p) {
                    continue;
                }
                let Ok(b) = backup(&p, stage, &mut nb) else { d.batch_refuse(2, x.n, b"delete", &x.key, WRITE, &failed) };
                if !noted(Undo::File(p.clone(), b), || fs::remove_file(path_of(&p)).is_ok() && !is_file(&p)) {
                    d.batch_refuse(2, x.n, b"delete", &x.key, WRITE, &failed);
                }
            }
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
    state().undo = None;
}

#[cfg(test)]
mod tests {
    use super::decode;

    #[test]
    fn strict_base64() {
        assert_eq!(decode(b""), Some(Vec::new()));
        assert_eq!(decode(b"QQ=="), Some(b"A".to_vec()));
        assert_eq!(decode(b"QUI="), Some(b"AB".to_vec()));
        assert_eq!(decode(b"QUJD"), Some(b"ABC".to_vec()));
        assert_eq!(decode(b"+/8="), Some(vec![0xfb, 0xff]));
        for bad in [&b"QQ"[..], b"QQ=", b"Q", b"***", b"QR==", b"QUK=", b"QQ==QQ==", b"Q===", b"====", b"QU JD", b"_-8=", b"QQ==x", b"=QQ="] {
            assert_eq!(decode(bad), None, "{:?}", String::from_utf8_lossy(bad));
        }
    }
}
