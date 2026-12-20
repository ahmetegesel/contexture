//! The front-door gate at dispatch: every key, prefix, value, and module declaration a store
//! function takes meets the storage core's key rule, its namespace pattern, and its declaration
//! rule before any driver runs. A put's and a batch's stdin are staged in a scratch file (a
//! batch's without its NUL bytes), checked there, and handed to the driver as its stdin, the file
//! unlinked before the exec.

use std::io::{Read, Write};

use ctx_core::store_rule::{
    check_search_limit, check_search_mode, key_admits, key_ok, list_prefix_ok, whole_prefix_ok,
    KeyFacts, KeyPatternRefusal, SearchRefusal,
};

use super::{arm, err_line, held, Res, INVALID, NOT_FOUND, READ, WRITE};
use crate::drawer::under;
use crate::posix::unescape;
use crate::store_data;
use crate::sys::{
    dirname, env_bytes, is_dir, is_root, mkdir_p, mktemp, path_of, q, readable, writable,
};

pub const CAP: u64 = 16_777_216;

/// kr_esc: the payload escape, so a key named in a refusal stays one line.
pub fn kr_esc(s: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(s.len());
    for &c in s {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'\n' => o.extend_from_slice(b"\\n"),
            b'\t' => o.extend_from_slice(b"\\t"),
            b'\r' => o.extend_from_slice(b"\\r"),
            _ => o.push(c),
        }
    }
    o
}

/// One namespace's validated declaration and the key facts read from it, read once per call.
#[derive(Default)]
pub struct Decl {
    read: bool,
    pub ns: Vec<u8>,
    pub decl: Option<ctx_core::store_rule::Declaration>,
    pub suffix: Vec<u8>,
    pub pattern: Vec<u8>,
    pub multi: bool,
}

impl Decl {
    pub fn facts(&self) -> KeyFacts {
        KeyFacts {
            suffix: self.suffix.clone(),
            pattern: self.pattern.clone(),
        }
    }
}

/// What the gate staged: the file, and a batch's bytes kept for the freeze's second check.
#[derive(Default)]
pub struct Staged {
    pub file: Option<Vec<u8>>,
    pub wire: Option<Vec<u8>>,
}

/// The workspace root the resolver finds for a declaration: the walk up from the working folder
/// to the nearest folder holding `.contexture`, its root tested before the walk stops, else the
/// working folder.
fn workspace_root(pwd: &[u8]) -> Vec<u8> {
    let mut ws = pwd.to_vec();
    loop {
        if !ws.is_empty() && is_dir(&under(&ws, b".contexture")) {
            return ws;
        }
        if ws.is_empty() || is_root(&ws) {
            return pwd.to_vec();
        }
        let up = dirname(&ws);
        if up == ws || up.is_empty() {
            return pwd.to_vec();
        }
        ws = up;
    }
}

impl Res {
    fn kv_fail(&self, rc: i32, code: &str, msg: &[u8]) -> ! {
        err_line(&q(&[
            &self.method,
            b": error: ",
            msg,
            b" (",
            code.as_bytes(),
            b")",
        ]));
        super::bail(rc)
    }

    /// The one namespace declaration read and validated at the front door: parse and field
    /// checks through the pure core, refusals mapped to today's codes and lines under the
    /// dispatched function's label. A malformed declaration and a malformed field line refuse
    /// rc 1 ERR_INVALID_ARGUMENT, an undeclared namespace rc 1 ERR_ENTITY_NOT_FOUND, and an
    /// unreadable declaration rc 2 ERR_STORAGE_READ.
    pub fn ensure_decl(&mut self, ns: &[u8]) {
        if self.decl.read {
            return;
        }
        self.decl.read = true;
        let ws = workspace_root(&self.pwd);
        match store_data::read_declaration(&ws, ns) {
            Ok((decl, _path)) => {
                self.decl.ns = ns.to_vec();
                self.decl.multi = ctx_core::store_rule::multi(&decl.key);
                self.decl.suffix = decl.suffix.clone();
                self.decl.pattern = decl.key.clone();
                self.decl.decl = Some(decl);
            }
            Err((code, msg)) => {
                let (rc, c): (i32, &str) = match code {
                    3 => (1, NOT_FOUND),
                    2 => (2, READ),
                    _ => (1, INVALID),
                };
                self.kv_fail(rc, c, &msg);
            }
        }
    }

    fn kv_malformed(&self, key: &[u8]) -> ! {
        self.kv_fail(1, INVALID, &q(&[b"malformed key '", &kr_esc(key), b"'"]))
    }

    fn kv_pattern(&self, key: &[u8], pattern: &[u8]) -> ! {
        self.kv_fail(
            1,
            INVALID,
            &q(&[
                b"key '",
                &kr_esc(key),
                b"' does not match the namespace pattern '",
                pattern,
                b"'",
            ]),
        )
    }

    /// Keys against the pure core entry, every malformed key in order before the first pattern
    /// refusal, preserving the gate's shape-first order across a batched get.
    fn kv_keys(&self, keys: &[Vec<u8>]) {
        let facts = self.decl.facts();
        let mut first_pattern: Option<(Vec<u8>, Vec<u8>)> = None;
        for key in keys {
            match key_admits(&facts, key) {
                Err(KeyPatternRefusal::Malformed) => self.kv_malformed(key),
                Err(KeyPatternRefusal::Pattern { pattern }) => {
                    if first_pattern.is_none() {
                        first_pattern = Some((key.clone(), pattern));
                    }
                }
                Ok(()) => {}
            }
        }
        if let Some((key, pattern)) = first_pattern {
            self.kv_pattern(&key, &pattern);
        }
    }

    /// A key's rule first, then its namespace's pattern, through the pure core entry.
    fn kv_key(&self, key: &[u8]) {
        let facts = self.decl.facts();
        if let Err(r) = key_admits(&facts, key) {
            match r {
                KeyPatternRefusal::Malformed => self.kv_malformed(key),
                KeyPatternRefusal::Pattern { pattern } => self.kv_pattern(key, &pattern),
            }
        }
    }

    /// Only the key rule's malformed side, for a call whose extra-argument refusal the driver
    /// still names first.
    fn kv_key_malformed(&self, key: &[u8]) {
        let facts = self.decl.facts();
        if !key_ok(key, &facts.suffix, self.decl.multi) {
            self.kv_malformed(key);
        }
    }

    fn kv_list_prefix(&self, prefix: &[u8]) {
        if !list_prefix_ok(prefix, &self.decl.suffix, self.decl.multi) {
            self.kv_fail(
                1,
                INVALID,
                &q(&[b"malformed key prefix '", &kr_esc(prefix), b"'"]),
            );
        }
    }

    fn kv_whole_prefix(&self, prefix: &[u8]) {
        if !whole_prefix_ok(prefix, &self.decl.suffix, self.decl.multi) {
            self.kv_fail(
                1,
                INVALID,
                &q(&[b"malformed key prefix '", &kr_esc(prefix), b"'"]),
            );
        }
    }

    /// One search refusal under the store.search label, its exact today's line; the section
    /// clash keeps its inner frame, doubled by design.
    pub fn search_fail(&self, r: SearchRefusal, registered: &[&[u8]]) -> ! {
        match r {
            SearchRefusal::Args => self.kv_fail(
                1,
                INVALID,
                b"store.search takes the namespace, the mode, and an optional limit",
            ),
            SearchRefusal::MalformedMode { mode } => {
                self.kv_fail(1, INVALID, &q(&[b"malformed mode '", &mode, b"'"]))
            }
            SearchRefusal::MalformedLimit { limit } => self.kv_fail(
                1,
                INVALID,
                &q(&[
                    b"--limit takes a number, 0 for every result: '",
                    &limit,
                    b"'",
                ]),
            ),
            SearchRefusal::ModeNotRegistered { mode } => {
                let names: Vec<Vec<u8>> = if registered.is_empty() {
                    vec![b"exact".to_vec()]
                } else {
                    registered.iter().map(|m| m.to_vec()).collect()
                };
                let list = names.join(&b", "[..]);
                self.kv_fail(
                    1,
                    "ERR_CAPABILITY_UNSUPPORTED",
                    &q(&[
                        b"mode '",
                        &mode,
                        b"' is not registered; registered modes: ",
                        &list,
                    ]),
                )
            }
            SearchRefusal::DuplicateQuery => {
                self.kv_fail(1, INVALID, b"duplicate payload line 'query='")
            }
            SearchRefusal::UnknownPayloadLine { line } => self.kv_fail(
                1,
                INVALID,
                &q(&[b"unknown payload line '", &line, b"' (query= only)"]),
            ),
            SearchRefusal::MissingQuery => self.kv_fail(1, INVALID, b"missing the query payload"),
            SearchRefusal::EmptyQuery => self.kv_fail(1, INVALID, b"the search query is empty"),
            SearchRefusal::SectionClash { key } => self.kv_fail(
                1,
                INVALID,
                &q(&[
                    b"store.search: error: key '",
                    &key,
                    b"' matches document rules with different sections",
                ]),
            ),
        }
    }

    /// kv_stage: stdin staged in a file of the per verb scratch root, else the drawer's scratch,
    /// else the system temp's contexture folder for this user; a batch (wire) without its NUL
    /// bytes. From the staging on a hangup, interrupt, or termination removes the file and exits
    /// 129, 130, or 143. Answers the bytes staged, a batch's kept.
    fn kv_stage(&mut self, wire: bool) -> u64 {
        arm();
        let scratch = env_bytes("CTX_SCRATCH_ROOT");
        let tmp = q(&[&self.ctx, b"/tmp"]);
        let usable = |d: &[u8]| (is_dir(d) || mkdir_p(d)) && writable(d);
        let dir = if !scratch.is_empty() && usable(&scratch) {
            scratch
        } else if usable(&tmp) {
            tmp
        } else {
            let mut base = env_bytes("TMPDIR");
            if base.is_empty() {
                base = b"/tmp".to_vec();
            }
            let d = q(&[&base, b"/contexture-", &env_bytes("USER")]);
            mkdir_p(&d);
            d
        };
        let Some((path, mut file)) = mktemp(&q(&[&dir, b"/store-gate."])) else {
            self.kv_fail(2, WRITE, b"cannot stage the payload")
        };
        held().stage = Some(path.clone());
        self.staged.file = Some(path);
        let mut kept = wire.then(Vec::new);
        let mut buf = vec![0u8; 1 << 16];
        let mut size = 0u64;
        let Ok(mut input) = crate::sys::stdin_reader() else {
            self.kv_fail(2, WRITE, b"cannot stage the payload")
        };
        loop {
            let n = match input.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => self.kv_fail(2, WRITE, b"cannot stage the payload"),
            };
            let chunk: Vec<u8>;
            let bytes = if let Some(k) = kept.as_mut() {
                chunk = buf[..n].iter().copied().filter(|&c| c != 0).collect();
                k.extend_from_slice(&chunk);
                &chunk[..]
            } else {
                &buf[..n]
            };
            if file.write_all(bytes).is_err() {
                self.kv_fail(2, WRITE, b"cannot stage the payload");
            }
            size += bytes.len() as u64;
        }
        self.staged.wire = kept;
        size
    }

    /// kv_value: a put's value staged and held to the cap.
    fn kv_value(&mut self, key: &[u8]) {
        let size = self.kv_stage(false);
        if size > CAP {
            self.kv_fail(
                1,
                INVALID,
                &q(&[
                    b"the value of key '",
                    key,
                    b"' is ",
                    size.to_string().as_bytes(),
                    b" bytes, past the 16 MiB cap (16777216 bytes)",
                ]),
            );
        }
    }

    /// kv_batch: the batch payload staged, then every action's key against the key rule and the
    /// module pattern, and every put's decoded value size (the trailing padding run aside),
    /// checked in action order as the driver parses them; a line outside the wire's shape ends
    /// the check there, so the driver names it.
    fn kv_batch(&mut self, ns: &[u8]) {
        self.kv_stage(true);
        self.ensure_decl(ns);
        let wire = self.staged.wire.take().unwrap_or_default();
        let facts = self.decl.facts();
        let bad = batch_check(&wire, &facts);
        self.staged.wire = Some(wire);
        if let Some((n, op, key, why)) = bad {
            let mut line = q(&[
                b"store.batch: error: action ",
                n.to_string().as_bytes(),
                b" (",
                &op,
                b" '",
                &key,
                b"'): ",
            ]);
            match why {
                Why::Size(s) => line.extend_from_slice(&q(&[
                    b"the value of key '",
                    &key,
                    b"' is ",
                    s.to_string().as_bytes(),
                    b" bytes, past the 16 MiB cap (16777216 bytes) (ERR_INVALID_ARGUMENT)",
                ])),
                Why::Malformed => line.extend_from_slice(&q(&[
                    b"malformed key '",
                    &key,
                    b"' (ERR_INVALID_ARGUMENT)",
                ])),
                Why::Pattern(pattern) => line.extend_from_slice(&q(&[
                    b"key '",
                    &key,
                    b"' does not match the namespace pattern '",
                    &pattern,
                    b"' (ERR_INVALID_ARGUMENT)",
                ])),
            }
            err_line(&line);
            super::bail(1);
        }
    }

    /// kv_gate: the gate's checks for the dispatched function; a function that takes no key,
    /// prefix, value, or declaration passes untouched, and an argument count the driver refuses
    /// is left to it.
    pub fn kv_gate(&mut self, a: &[Vec<u8>]) {
        let ns = a.first().cloned().unwrap_or_default();
        match self.method.as_slice() {
            b"store.get" if a.len() >= 2 => {
                self.ensure_decl(&ns);
                self.kv_keys(&a[1..]);
            }
            b"store.put" | b"store.delete" if a.len() >= 2 => {
                self.ensure_decl(&ns);
                if a.len() > 2 {
                    self.kv_key_malformed(&a[1]);
                } else {
                    self.kv_key(&a[1]);
                }
                if self.method == b"store.put" {
                    self.kv_value(&a[1]);
                }
            }
            b"store.list" => {
                if !a.is_empty() {
                    self.ensure_decl(&ns);
                }
                if a.len() >= 2 && !a[1].is_empty() {
                    self.kv_list_prefix(&a[1]);
                }
            }
            b"store.promote" if a.len() >= 2 => {
                self.ensure_decl(&ns);
                self.kv_whole_prefix(&a[1]);
            }
            b"store.cond" if a.len() >= 3 => {
                self.ensure_decl(&ns);
                if a.len() == 4 && (a[1] == b"put" || a[1] == b"delete") {
                    self.kv_key(&a[2]);
                } else {
                    self.kv_key_malformed(&a[2]);
                }
                if a[1] == b"put" {
                    self.kv_value(&a[2]);
                }
            }
            b"store.batch" if !a.is_empty() => {
                self.ensure_decl(&ns);
                if a.len() == 1 {
                    self.kv_batch(&ns);
                }
            }
            b"store.scan" if !a.is_empty() => self.ensure_decl(&ns),
            b"store.search" => {
                if a.len() < 2 || a.len() > 3 {
                    self.search_fail(SearchRefusal::Args, &[]);
                }
                if let Err(r) = check_search_mode(&a[1]) {
                    self.search_fail(r, &[]);
                }
                if let Err(r) = check_search_limit(a.get(2).map(Vec::as_slice)) {
                    self.search_fail(r, &[]);
                }
                self.ensure_decl(&ns);
            }
            b"storage.health" | b"storage.leftovers" => {
                if a.is_empty() {
                    self.kv_fail(1, INVALID, &q(&[&self.method, b" takes the namespace"]));
                }
                if a.len() > 1 {
                    self.kv_fail(1, INVALID, &q(&[b"unexpected argument '", &a[1], b"'"]));
                }
                self.ensure_decl(&ns);
            }
            b"storage.sweep" if !a.is_empty() => {
                self.ensure_decl(&ns);
                for arg in &a[1..] {
                    if let crate::flags::Kind::Flag {
                        name: b"prefix",
                        value: Some(p),
                    } = crate::flags::classify(arg)
                    {
                        self.kv_whole_prefix(p);
                    }
                }
            }
            _ => {}
        }
    }

    /// kv_handoff: the staged payload becomes the driver's stdin, its file unlinked before the
    /// exec; from here a signal takes its default action again.
    pub fn kv_handoff(&self) {
        let Some(file) = self.staged.file.clone() else {
            return;
        };
        if !readable(&file) {
            self.kv_fail(2, WRITE, b"cannot stage the payload");
        }
        let Ok(f) = std::fs::File::open(path_of(&file)) else {
            self.kv_fail(2, WRITE, b"cannot stage the payload")
        };
        if !crate::sys::stdin_from(&f) {
            self.kv_fail(2, WRITE, b"cannot stage the payload");
        }
        drop(f);
        let _ = crate::sys::remove_file(&file);
        let mut h = held();
        h.stage = None;
        h.armed = false;
    }
}

/// Why the batch check stopped at an action: the malformed key rule, the module pattern, or the
/// value cap.
#[derive(Debug, PartialEq, Eq)]
enum Why {
    Malformed,
    Pattern(Vec<u8>),
    Size(u64),
}

/// The batch check over the staged lines: the first failing action, its 1 based number, its
/// operation, its escaped key, and its badness; none when every action passes or a line outside
/// the wire's shape ends the check.
type Found = (usize, Vec<u8>, Vec<u8>, Why);

fn batch_check(wire: &[u8], facts: &KeyFacts) -> Option<Found> {
    struct Act {
        op: Vec<u8>,
        key: Option<Vec<u8>>,
        val: Option<Vec<u8>>,
    }
    let mut n = 0usize;
    let mut open: Option<Act> = None;
    let mut done: Vec<(usize, Vec<u8>, Vec<u8>)> = Vec::new();
    // the action that ends: None passes on, Some(Err(())) stops the check passing; the key rule
    // and the value cap are checked here in action order as the gate always did, the pattern
    // after the whole walk so every malformed key still refuses first
    let shut = |act: Act,
                n: &mut usize,
                done: &mut Vec<(usize, Vec<u8>, Vec<u8>)>|
     -> Result<Option<Found>, ()> {
        *n += 1;
        let key = match act.key {
            Some(k) if !k.is_empty() => k,
            _ => return Err(()),
        };
        if !key_ok(
            &key,
            &facts.suffix,
            ctx_core::store_rule::multi(&facts.pattern),
        ) {
            return Ok(Some((*n, act.op, kr_esc(&key), Why::Malformed)));
        }
        if act.op == b"put" {
            if let Some(v) = &act.val {
                let l = v.len() - v.iter().rev().take_while(|&&c| c == b'=').count();
                let size = (l as u64) * 3 / 4;
                if size > CAP {
                    return Ok(Some((*n, act.op.clone(), kr_esc(&key), Why::Size(size))));
                }
            }
        }
        done.push((*n, act.op, key));
        Ok(None)
    };
    let body = wire.strip_suffix(b"\n").unwrap_or(wire);
    if wire.is_empty() {
        return None;
    }
    for raw in body.split(|&c| c == b'\n') {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if line.is_empty() {
            continue;
        }
        if let Some(op) = line.strip_prefix(b"action=") {
            if let Some(act) = open.take() {
                match shut(act, &mut n, &mut done) {
                    Err(()) => return None,
                    Ok(Some(bad)) => return Some(bad),
                    Ok(None) => {}
                }
            }
            if op != b"put" && op != b"delete" {
                return None;
            }
            open = Some(Act {
                op: op.to_vec(),
                key: None,
                val: None,
            });
        } else if let Some(k) = line.strip_prefix(b"key=") {
            match open.as_mut() {
                Some(act) if act.key.is_none() => act.key = Some(unescape(k)),
                _ => return None,
            }
        } else if line.strip_prefix(b"if-match=").is_some() {
            match open.as_mut() {
                Some(_) => {}
                _ => return None,
            }
        } else {
            let v = line.strip_prefix(b"value_b64=")?;
            match open.as_mut() {
                Some(act) if act.val.is_none() => act.val = Some(v.to_vec()),
                _ => return None,
            }
        }
    }
    match open.map(|act| shut(act, &mut n, &mut done)) {
        Some(Err(())) => return None,
        Some(Ok(Some(bad))) => return Some(bad),
        Some(Ok(None)) | None => {}
    }
    for (n, op, key) in done {
        if let Err(KeyPatternRefusal::Pattern { pattern }) = key_admits(facts, &key) {
            return Some((n, op, kr_esc(&key), Why::Pattern(pattern)));
        }
    }
    None
}

/// move_staged's payload test: the staged batch holds actions and every one is a delete.
pub fn deletes_only(wire: &[u8]) -> bool {
    let body = wire.strip_suffix(b"\n").unwrap_or(wire);
    let mut n = 0;
    if !wire.is_empty() {
        for raw in body.split(|&c| c == b'\n') {
            let line = raw.strip_suffix(b"\r").unwrap_or(raw);
            if line.starts_with(b"action=") {
                if line != b"action=delete" {
                    return false;
                }
                n += 1;
            }
        }
    }
    n > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(w: &str) -> Option<(usize, String, String, Why)> {
        let facts = KeyFacts {
            suffix: Vec::new(),
            pattern: b"<a>".to_vec(),
        };
        batch_check(w.as_bytes(), &facts).map(|(n, o, k, why)| {
            (
                n,
                String::from_utf8(o).unwrap(),
                String::from_utf8(k).unwrap(),
                why,
            )
        })
    }

    #[test]
    fn the_batch_check() {
        assert_eq!(check("action=put\nkey=a\nvalue_b64=QQ==\n"), None);
        assert_eq!(
            check("action=put\nkey=a\nvalue_b64=QQ==\naction=delete\nkey=b c\n"),
            Some((2, "delete".into(), "b c".into(), Why::Malformed))
        );
        assert_eq!(
            check("action=put\r\nkey=a\\nb\r\n\r\n"),
            Some((1, "put".into(), "a\\nb".into(), Why::Malformed))
        );
        assert_eq!(
            check("action=put\nkey=\naction=delete\nkey=bad key\n"),
            None,
            "an empty key stops the check"
        );
        assert_eq!(check("action=move\nkey=bad key\n"), None);
        assert_eq!(check("key=bad key\n"), None);
        assert_eq!(check("action=put\nkey=a\nkey=b\n"), None);
        assert_eq!(
            check("action=put\nvalue_b64=x\nvalue_b64=y\nkey=bad key"),
            None
        );
        assert_eq!(
            check("action=delete\nkey=ok\nvalue_b64=QQ==\nnoise\naction=put\nkey=bad key\n"),
            None
        );
        assert_eq!(
            check("action=put\nkey=bad key"),
            Some((1, "put".into(), "bad key".into(), Why::Malformed))
        );
        let big = format!(
            "action=put\nkey=a\nvalue_b64={}==\n",
            "A".repeat(22_369_622)
        );
        assert_eq!(
            check(&big),
            None,
            "a value decoding to the cap itself passes"
        );
        let over = format!("action=put\nkey=a\nvalue_b64={}\n", "A".repeat(22_369_624));
        assert_eq!(
            check(&over),
            Some((1, "put".into(), "a".into(), Why::Size(16_777_218)))
        );
        let at = format!("action=put\nkey=a\nvalue_b64={}\n", "A".repeat(22_369_621));
        assert_eq!(check(&at), None);
    }

    #[test]
    fn the_escape_and_the_delete_only_test() {
        assert_eq!(kr_esc(b"a\\b\nc\td\re"), b"a\\\\b\\nc\\td\\re");
        assert!(deletes_only(
            b"action=delete\nkey=a\r\naction=delete\nkey=b"
        ));
        assert!(!deletes_only(b"action=delete\nkey=a\naction=put\nkey=b\n"));
        assert!(!deletes_only(b"\n"));
        assert!(!deletes_only(b""));
    }
}
