//! The front-door gate at dispatch: every key, prefix, value, and module declaration a store
//! function takes meets the storage core's key rule, its namespace pattern, and its declaration
//! rule before any driver runs. A put's and a batch's stdin are staged in a scratch file (a
//! batch's without its NUL bytes), checked there, and handed to the driver as its stdin, the file
//! unlinked before the exec.

use std::io::{Read, Write};

use ctx_core::store_rule::key::{key_admits_for, reserved_area};
use ctx_core::store_rule::{
    check_search_limit, check_search_mode, key_admits, key_ok, list_prefix_ok_for, whole_prefix_ok,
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

/// Which front-door admission a call carries: the module data program and plain store paths keep
/// the strict key rule and namespace pattern, while the shared logic's record path admits valid
/// keys under storage's reserved `_decl` and `_trace` areas ahead of both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Admission {
    #[default]
    Module,
    RecordPath,
}

fn reserved_key(key: &[u8], admission: Admission) -> bool {
    admission == Admission::RecordPath && reserved_area(key).is_some()
}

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

/// One namespace's declaration and the key facts read from it, read once per call: a valid
/// declaration fills the facts, and a malformed, undeclared, or unreadable one keeps the empty
/// default facts and its refusal until the declaration gate is reached.
#[derive(Default)]
pub struct Decl {
    read: bool,
    pub ns: Vec<u8>,
    pub decl: Option<ctx_core::store_rule::Declaration>,
    pub suffix: Vec<u8>,
    pub pattern: Vec<u8>,
    pub multi: bool,
    refusal: Option<(i32, &'static str, Vec<u8>)>,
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

    /// The one namespace declaration read at the front door, best effort: a valid declaration
    /// fills the key facts, and a malformed, undeclared, or unreadable one leaves the empty
    /// default facts and its refusal for the declaration gate.
    fn read_best(&mut self, ns: &[u8]) {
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
                let (rc, c): (i32, &'static str) = match code {
                    3 => (1, NOT_FOUND),
                    2 => (2, READ),
                    _ => (1, INVALID),
                };
                self.decl.refusal = Some((rc, c, msg));
            }
        }
    }

    /// The declaration gate: parse and field checks through the pure core, refusals mapped to
    /// today's codes and lines under the dispatched function's label. A malformed declaration
    /// and a malformed field line refuse rc 1 ERR_INVALID_ARGUMENT, an undeclared namespace rc 1
    /// ERR_ENTITY_NOT_FOUND, and an unreadable declaration rc 2 ERR_STORAGE_READ.
    pub fn ensure_decl(&mut self, ns: &[u8]) {
        self.read_best(ns);
        if let Some((rc, code, msg)) = self.decl.refusal.clone() {
            self.kv_fail(rc, code, &msg);
        }
    }

    fn kv_malformed(&self, key: &[u8]) -> ! {
        self.kv_fail(1, INVALID, &q(&[b"malformed key '", &kr_esc(key), b"'"]))
    }

    fn kv_pattern_refuse(&self, key: &[u8], pattern: &[u8]) -> ! {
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

    /// The gate's key rule pass before the declaration gate, with the declaration's suffix and
    /// multi facts when it parses and the empty default when it does not; every malformed key
    /// refuses in order before the first pattern refusal across a batched get.
    fn kv_key_rules(&self, keys: &[Vec<u8>], admission: Admission) {
        for key in keys {
            self.kv_key_rule(key, admission);
        }
    }

    /// One key's key rule before the declaration gate; a reserved key on the record path passes
    /// ahead of the strict key rule while keeping its 512-byte cap and non-empty segments.
    fn kv_key_rule(&self, key: &[u8], admission: Admission) {
        if reserved_key(key, admission) {
            if key_admits_for(&self.decl.facts(), key, true).is_err() {
                self.kv_malformed(key);
            }
            return;
        }
        if !key_ok(key, &self.decl.suffix, self.decl.multi) {
            self.kv_malformed(key);
        }
    }

    /// The namespace pattern after the declaration gate, over a key the key rule passed; a
    /// reserved key on the record path passes ahead of the module pattern.
    fn kv_pattern(&self, key: &[u8], admission: Admission) {
        if reserved_key(key, admission) {
            if key_admits_for(&self.decl.facts(), key, true).is_err() {
                self.kv_malformed(key);
            }
            return;
        }
        let facts = self.decl.facts();
        match key_admits(&facts, key) {
            Err(KeyPatternRefusal::Malformed) => self.kv_malformed(key),
            Err(KeyPatternRefusal::Pattern { pattern }) => self.kv_pattern_refuse(key, &pattern),
            Ok(()) => {}
        }
    }

    fn kv_patterns(&self, keys: &[Vec<u8>], admission: Admission) {
        for key in keys {
            self.kv_pattern(key, admission);
        }
    }

    /// The listing prefix check: the record path admits a valid prefix under a reserved area
    /// while plain store paths keep the strict prefix rule and refuse a leading underscore area.
    fn kv_list_prefix(&self, prefix: &[u8], admission: Admission) {
        if !list_prefix_ok_for(
            prefix,
            &self.decl.suffix,
            self.decl.multi,
            admission == Admission::RecordPath,
        ) {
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

    /// The per-verb stage file in the scratch root, else the drawer's scratch, else the system
    /// temp's contexture folder for this user, created and registered under the signal hold.
    fn open_stage(&self) -> Option<(Vec<u8>, std::fs::File)> {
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
        let mut h = held();
        let (path, file) = mktemp(&q(&[&dir, b"/store-gate."]))?;
        h.stage = Some(path.clone());
        Some((path, file))
    }

    /// A registered empty stage placeholder while a batch's stdin is read, so a held stdin shows
    /// its stage; the caller clears it before the gate stages the payload normally.
    pub(super) fn stage_placeholder(&self) {
        arm();
        drop(self.open_stage());
    }

    pub(super) fn clear_placeholder(&self) {
        let mut h = held();
        if let Some(p) = h.stage.take() {
            let _ = crate::sys::remove_file(&p);
        }
        h.armed = false;
    }

    /// kv_stage: stdin staged in a file of the per verb scratch root, else the drawer's scratch,
    /// else the system temp's contexture folder for this user; a batch (wire) without its NUL
    /// bytes. From the staging on a hangup, interrupt, or termination removes the file and exits
    /// 129, 130, or 143. Answers the bytes staged, a batch's kept.
    fn kv_stage(&mut self, wire: bool) -> u64 {
        arm();
        let Some((path, mut file)) = self.open_stage() else {
            self.kv_fail(2, WRITE, b"cannot stage the payload")
        };
        self.staged.file = Some(path);
        let mut kept = wire.then(Vec::new);
        let mut size = 0u64;
        if let Some(bytes) = self.input.take() {
            for chunk in bytes.chunks(1 << 16) {
                let Some(n) = write_staged(&mut file, &mut kept, chunk) else {
                    self.kv_fail(2, WRITE, b"cannot stage the payload")
                };
                size += n;
            }
        } else {
            let mut buf = vec![0u8; 1 << 16];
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
                let Some(written) = write_staged(&mut file, &mut kept, &buf[..n]) else {
                    self.kv_fail(2, WRITE, b"cannot stage the payload")
                };
                size += written;
            }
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

    /// kv_batch: the batch payload staged, then every action's key against the key rule (and,
    /// when the argv shape is valid and the declaration parses, the module pattern), and every
    /// put's decoded value size (the trailing padding run aside), checked in action order as
    /// the driver parses them; a line outside the wire's shape ends the check there, so the
    /// driver names it.
    fn kv_batch(&mut self, ns: &[u8], with_pattern: bool, admission: Admission) {
        self.kv_stage(true);
        self.read_best(ns);
        let wire = self.staged.wire.take().unwrap_or_default();
        if let Err(refusal) = ctx_core::store_rule::condition::wire_conditions(&wire) {
            self.staged.wire = Some(wire);
            err_line(&refusal.line());
            super::bail(1);
        }
        let facts = self.decl.facts();
        let check_pattern = with_pattern && self.decl.decl.is_some();
        let bad = batch_check(&wire, &facts, check_pattern, admission);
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
    /// prefix, value, or declaration passes untouched. The key rule, prefix, and value checks
    /// run first with the declaration's facts read best effort, then a valid argv shape meets
    /// the declaration gate and the namespace pattern; an argument shape the driver refuses
    /// still reaches the driver's own refusal before any declaration refusal.
    pub fn kv_gate(&mut self, a: &[Vec<u8>], admission: Admission) {
        let ns = a.first().cloned().unwrap_or_default();
        match self.method.as_slice() {
            b"store.get" if a.len() >= 2 => {
                self.read_best(&ns);
                self.kv_key_rules(&a[1..], admission);
                self.ensure_decl(&ns);
                self.kv_patterns(&a[1..], admission);
            }
            b"store.put" | b"store.delete" if a.len() >= 2 => {
                self.read_best(&ns);
                self.kv_key_rule(&a[1], admission);
                if self.method == b"store.put" {
                    self.kv_value(&a[1]);
                }
                if a.len() == 2 {
                    self.ensure_decl(&ns);
                    self.kv_pattern(&a[1], admission);
                }
            }
            b"store.list" if !a.is_empty() => {
                self.read_best(&ns);
                if a.len() >= 2 && !a[1].is_empty() {
                    self.kv_list_prefix(&a[1], admission);
                }
                if a.len() <= 2 {
                    self.ensure_decl(&ns);
                }
            }
            b"store.promote" if a.len() >= 2 => {
                self.read_best(&ns);
                self.kv_whole_prefix(&a[1]);
                if a.len() == 2 {
                    self.ensure_decl(&ns);
                }
            }
            b"store.cond" if a.len() >= 3 => {
                self.read_best(&ns);
                self.kv_key_rule(&a[2], admission);
                if a[1] == b"put" {
                    self.kv_value(&a[2]);
                }
                let valid_op = a[1] == b"put" || a[1] == b"delete";
                if a.len() == 4 && valid_op {
                    self.ensure_decl(&ns);
                    self.kv_pattern(&a[2], admission);
                }
            }
            b"store.batch" if !a.is_empty() => {
                self.kv_batch(&ns, a.len() == 1, admission);
                if a.len() == 1 {
                    self.ensure_decl(&ns);
                }
            }
            b"store.scan" if a.len() == 1 => self.ensure_decl(&ns),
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
            b"storage.health" | b"storage.leftovers" | b"storage.place" => {
                if a.is_empty() {
                    self.kv_fail(1, INVALID, &q(&[&self.method, b" takes the namespace"]));
                }
                if a.len() > 1 {
                    self.kv_fail(1, INVALID, &q(&[b"unexpected argument '", &a[1], b"'"]));
                }
                self.ensure_decl(&ns);
            }
            b"storage.healths" => {
                if a.is_empty() {
                    self.kv_fail(1, INVALID, &q(&[&self.method, b" takes the namespaces"]));
                }
                for ns in a {
                    self.decl = Decl::default();
                    self.ensure_decl(ns);
                }
            }
            b"storage.sweep" if !a.is_empty() => {
                self.read_best(&ns);
                for arg in &a[1..] {
                    if let crate::flags::Kind::Flag {
                        name: b"prefix",
                        value: Some(p),
                    } = crate::flags::classify(arg)
                    {
                        self.kv_whole_prefix(p);
                    }
                }
                if sweep_args_valid(a) {
                    self.ensure_decl(&ns);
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

fn write_staged(file: &mut std::fs::File, kept: &mut Option<Vec<u8>>, raw: &[u8]) -> Option<u64> {
    if let Some(k) = kept.as_mut() {
        let chunk: Vec<u8> = raw.iter().copied().filter(|&c| c != 0).collect();
        k.extend_from_slice(&chunk);
        file.write_all(&chunk).ok()?;
        Some(chunk.len() as u64)
    } else {
        file.write_all(raw).ok()?;
        Some(raw.len() as u64)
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

/// Whether a sweep argv would reach the declaration read, or the driver refuses its argument
/// shape first: the driver's own argument loop and prefix/loose conflict, mirrored so the gate
/// defers its declaration refusal exactly where the old driver refused arguments before it.
fn sweep_args_valid(a: &[Vec<u8>]) -> bool {
    if a.is_empty() {
        return false;
    }
    let (mut loose, mut prefix): (bool, Vec<u8>) = (false, Vec::new());
    let mut seen: Vec<Vec<u8>> = Vec::new();
    for arg in &a[1..] {
        let flag = arg.split(|&c| c == b'=').next().unwrap_or(arg).to_vec();
        if seen.contains(&flag) {
            return false;
        }
        seen.push(flag);
        match arg.as_slice() {
            b"--dry-run" | b"--delete" => {}
            b"--loose" => loose = true,
            _ if arg.starts_with(b"--stamp=") => {
                let stamp = &arg[8..];
                if stamp.is_empty()
                    || stamp[0] == b'-'
                    || !stamp
                        .iter()
                        .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
                {
                    return false;
                }
            }
            _ if arg.starts_with(b"--prefix=") => {
                prefix = arg[9..].to_vec();
                if !(prefix.ends_with(b"/") && whole_prefix_ok(&prefix, b"", false)) {
                    return false;
                }
            }
            _ => return false,
        }
    }
    prefix.is_empty() || !loose
}

fn batch_check(
    wire: &[u8],
    facts: &KeyFacts,
    check_pattern: bool,
    admission: Admission,
) -> Option<Found> {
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
        if reserved_key(&key, admission) {
            if key_admits_for(facts, &key, true).is_err() {
                return Ok(Some((*n, act.op, kr_esc(&key), Why::Malformed)));
            }
        } else if !key_ok(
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
    if check_pattern {
        for (n, op, key) in done {
            if reserved_key(&key, admission) {
                continue;
            }
            if let Err(KeyPatternRefusal::Pattern { pattern }) = key_admits(facts, &key) {
                return Some((n, op, kr_esc(&key), Why::Pattern(pattern)));
            }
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
        batch_check(w.as_bytes(), &facts, true, Admission::Module).map(|(n, o, k, why)| {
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
