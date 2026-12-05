//! The key and value gate at dispatch: every key and prefix a store function takes and every
//! value it writes meets the storage core's one key rule before any driver runs. A put's and a
//! batch's stdin are staged in a scratch file (a batch's without its NUL bytes), checked there,
//! and handed to the driver as its stdin, the file unlinked before the exec.

use std::io::{Read, Write};

use super::{arm, err_line, held, Res, INVALID, WRITE};
use crate::drawer::under;
use crate::keyrule;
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

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Key,
    List,
    Whole,
}

/// The suffix and the multi segment flag of one namespace's declaration, read once.
#[derive(Default)]
pub struct Decl {
    read: bool,
    sfx: Vec<u8>,
    multi: bool,
}

/// What the gate staged: the file, and a batch's bytes kept for the freeze's second check.
#[derive(Default)]
pub struct Staged {
    pub file: Option<Vec<u8>>,
    pub wire: Option<Vec<u8>>,
}

/// The shell's ${s#*\n}: after the first newline, or the whole when it holds none.
fn after_nl(s: &[u8]) -> &[u8] {
    s.iter()
        .position(|&c| c == b'\n')
        .map_or(s, |i| &s[i + 1..])
}

/// The shell's ${s%%\n*}: up to the first newline.
fn upto_nl(s: &[u8]) -> &[u8] {
    s.iter().position(|&c| c == b'\n').map_or(s, |i| &s[..i])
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

    /// kv_decl: the namespace's suffix and key pattern through the data reader, from the
    /// workspace the drivers find (the walk up from the working folder, its root tested before
    /// the walk stops), read once; a declaration it cannot read leaves the refusal to the driver.
    fn kv_decl(&mut self, ns: &[u8]) {
        if self.decl.read {
            return;
        }
        self.decl.read = true;
        let pwd = self.pwd.clone();
        let mut ws = pwd.clone();
        loop {
            if !ws.is_empty() && is_dir(&under(&ws, b".contexture")) {
                break;
            }
            if ws.is_empty() || is_root(&ws) {
                ws = pwd;
                break;
            }
            let up = dirname(&ws);
            if up == ws || up.is_empty() {
                ws = pwd;
                break;
            }
            ws = up;
        }
        let (rc, out, _) = store_data::call(&ws, &[ns]);
        if rc != 0 {
            return;
        }
        let out = super::card::strip_nl(out);
        let rest = after_nl(after_nl(&out));
        self.decl.sfx = upto_nl(rest).to_vec();
        self.decl.multi = upto_nl(after_nl(rest)).ends_with(b"...>");
    }

    /// kv_check: each item under the rule; the first one outside it refuses with
    /// <message> '<item>'.
    fn kv_check(&mut self, mode: Mode, ns: &[u8], msg: &[u8], items: &[Vec<u8>]) {
        if mode == Mode::Whole || items.iter().any(|i| i.contains(&b'/')) {
            self.kv_decl(ns);
        }
        let (sfx, multi) = (&self.decl.sfx, self.decl.multi);
        for s in items {
            let ok = match mode {
                Mode::Key => keyrule::key_ok(s, sfx, multi),
                Mode::List => keyrule::list_prefix_ok(s, sfx, multi),
                Mode::Whole => keyrule::whole_prefix_ok(s, sfx, multi),
            };
            if !ok {
                self.kv_fail(1, INVALID, &q(&[msg, b" '", &kr_esc(s), b"'"]));
            }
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

    /// kv_batch: the batch payload staged, then every action's key and decoded value size (the
    /// trailing padding run aside) checked in action order as the driver parses them; a line
    /// outside the wire's shape ends the check there, so the driver names it.
    fn kv_batch(&mut self, ns: &[u8]) {
        self.kv_stage(true);
        self.kv_decl(ns);
        let wire = self.staged.wire.take().unwrap_or_default();
        let bad = batch_check(&wire, &self.decl.sfx, self.decl.multi);
        self.staged.wire = Some(wire);
        if let Some((n, op, key, size)) = bad {
            let mut line = q(&[
                b"store.batch: error: action ",
                n.to_string().as_bytes(),
                b" (",
                &op,
                b" '",
                &key,
                b"'): ",
            ]);
            match size {
                Some(s) => line.extend_from_slice(&q(&[
                    b"the value of key '",
                    &key,
                    b"' is ",
                    s.to_string().as_bytes(),
                    b" bytes, past the 16 MiB cap (16777216 bytes) (ERR_INVALID_ARGUMENT)",
                ])),
                None => line.extend_from_slice(&q(&[
                    b"malformed key '",
                    &key,
                    b"' (ERR_INVALID_ARGUMENT)",
                ])),
            }
            err_line(&line);
            super::bail(1);
        }
    }

    /// kv_gate: the gate's checks for the dispatched function; a function that takes no key,
    /// prefix, or value passes untouched, and an argument count the driver refuses is left to it.
    pub fn kv_gate(&mut self, a: &[Vec<u8>]) {
        let ns = a.first().cloned().unwrap_or_default();
        match self.method.as_slice() {
            b"store.get" if a.len() >= 2 => {
                self.kv_check(Mode::Key, &ns, b"malformed key", &a[1..])
            }
            b"store.put" | b"store.delete" if a.len() >= 2 => {
                self.kv_check(Mode::Key, &ns, b"malformed key", &a[1..2]);
                if self.method == b"store.put" {
                    self.kv_value(&a[1]);
                }
            }
            b"store.list" if a.len() >= 2 && !a[1].is_empty() => {
                self.kv_check(Mode::List, &ns, b"malformed key prefix", &a[1..2])
            }
            b"store.promote" if a.len() >= 2 => {
                self.kv_check(Mode::Whole, &ns, b"malformed key prefix", &a[1..2])
            }
            b"store.cond" if a.len() >= 3 => {
                self.kv_check(Mode::Key, &ns, b"malformed key", &a[2..3]);
                if a[1] == b"put" {
                    self.kv_value(&a[2]);
                }
            }
            b"storage.sweep" if !a.is_empty() => {
                for arg in &a[1..] {
                    if let crate::flags::Kind::Flag {
                        name: b"prefix",
                        value: Some(p),
                    } = crate::flags::classify(arg)
                    {
                        self.kv_check(Mode::Whole, &ns, b"malformed key prefix", &[p.to_vec()]);
                    }
                }
            }
            b"store.batch" if !a.is_empty() => self.kv_batch(&ns),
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

/// The batch check over the staged lines: the first failing action, its 1 based number, its
/// operation, its escaped key, and its decoded size when past the cap; none when every action
/// passes or a line outside the wire's shape ends the check.
type Found = (usize, Vec<u8>, Vec<u8>, Option<u64>);

fn batch_check(wire: &[u8], sfx: &[u8], multi: bool) -> Option<Found> {
    struct Act {
        op: Vec<u8>,
        key: Option<Vec<u8>>,
        val: Option<Vec<u8>>,
    }
    let mut n = 0usize;
    let mut open: Option<Act> = None;
    // the action that ends: None passes on, Some(Err(())) stops the check passing
    let shut = |act: Act, n: &mut usize| -> Result<Option<Found>, ()> {
        *n += 1;
        let key = match act.key {
            Some(k) if !k.is_empty() => k,
            _ => return Err(()),
        };
        if !keyrule::key_ok(&key, sfx, multi) {
            return Ok(Some((*n, act.op, kr_esc(&key), None)));
        }
        if act.op == b"put" {
            if let Some(v) = act.val {
                let l = v.len() - v.iter().rev().take_while(|&&c| c == b'=').count();
                let size = (l as u64) * 3 / 4;
                if size > CAP {
                    return Ok(Some((*n, act.op, kr_esc(&key), Some(size))));
                }
            }
        }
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
                match shut(act, &mut n) {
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
    match open.map(|act| shut(act, &mut n)) {
        Some(Ok(bad)) => bad,
        _ => None,
    }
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

    fn check(w: &str) -> Option<(usize, String, String, Option<u64>)> {
        batch_check(w.as_bytes(), b"", false).map(|(n, o, k, s)| {
            (
                n,
                String::from_utf8(o).unwrap(),
                String::from_utf8(k).unwrap(),
                s,
            )
        })
    }

    #[test]
    fn the_batch_check() {
        assert_eq!(check("action=put\nkey=a\nvalue_b64=QQ==\n"), None);
        assert_eq!(
            check("action=put\nkey=a\nvalue_b64=QQ==\naction=delete\nkey=b c\n"),
            Some((2, "delete".into(), "b c".into(), None))
        );
        assert_eq!(
            check("action=put\r\nkey=a\\nb\r\n\r\n"),
            Some((1, "put".into(), "a\\nb".into(), None))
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
            Some((1, "put".into(), "bad key".into(), None))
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
            Some((1, "put".into(), "a".into(), Some(16_777_218)))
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
