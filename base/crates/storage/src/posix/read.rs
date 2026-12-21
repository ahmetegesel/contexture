//! The reads: store.list, store.get (one key, or several in one batched answer), store.scan,
//! storage.health, and storage.place.

use std::fs;
use std::io::Read;

use super::{done, esc, q, Drv, INVALID, NOT_FOUND, READ};
use crate::sys::{is_dir, is_file, path_of, readable, searchable, writable};
use ctx_core::store_rule::KeyFacts;

pub(crate) const B64: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// RFC 4648 base64 with padding, on one line.
pub(crate) fn b64(v: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(v.len().div_ceil(3) * 4);
    for c in v.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        o.push(B64[(n >> 18) as usize & 63]);
        o.push(B64[(n >> 12) as usize & 63]);
        o.push(if c.len() > 1 {
            B64[(n >> 6) as usize & 63]
        } else {
            b'='
        });
        o.push(if c.len() > 2 {
            B64[n as usize & 63]
        } else {
            b'='
        });
    }
    o
}

/// A stored value as the batched read's JSON string: backslash, quote, tab, carriage return,
/// and newline escaped, every other byte below 0x20 as \u00xx, the rest as stored.
fn pack_value(v: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(v.len());
    for &c in v {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            b'\n' => o.extend_from_slice(b"\\n"),
            b'\t' => o.extend_from_slice(b"\\t"),
            b'\r' => o.extend_from_slice(b"\\r"),
            1..=31 => o.extend_from_slice(format!("\\u{:04x}", c).as_bytes()),
            _ => o.push(c),
        }
    }
    o
}

pub(crate) fn list(d: &mut Drv, a: &[Vec<u8>]) -> i32 {
    d.fname = b"store.list".to_vec();
    if a.is_empty() || a.len() > 2 {
        d.refuse(
            1,
            INVALID,
            b"store.list takes the namespace and an optional key prefix",
        );
    }
    let prefix = a.get(1).cloned().unwrap_or_default();
    d.store_data(b"store.list", &a[0]);
    let keys = d.list_keys(&prefix, false, true);
    let mut o = q(&[b"{\"namespace\":\"", &esc(&a[0]), b"\",\"keys\":["]);
    for (i, k) in keys.iter().enumerate() {
        if i > 0 {
            o.push(b',');
        }
        o.push(b'"');
        o.extend_from_slice(&esc(k));
        o.push(b'"');
    }
    o.extend_from_slice(b"]}\n");
    d.answer(&o);
    d.notice();
    done()
}

pub(crate) fn get(d: &mut Drv, a: &[Vec<u8>]) -> i32 {
    d.fname = b"store.get".to_vec();
    if a.len() < 2 {
        d.refuse(1, INVALID, b"store.get takes the namespace and the key");
    }
    if a.len() > 2 {
        return get_many(d, &a[0], &a[1..]);
    }
    let (ns, key) = (&a[0], &a[1]);
    d.store_data(b"store.get", ns);
    let Some(p) = d.read_path(key) else {
        d.refuse(
            1,
            NOT_FOUND,
            &q(&[b"key '", key, b"' not found in namespace '", ns, b"'"]),
        );
    };
    let cannot = q(&[b"cannot read key '", key, b"' in namespace '", ns, b"'"]);
    let Ok(mut f) = fs::File::open(path_of(&p)) else {
        d.refuse(2, READ, &cannot)
    };
    let mut buf = vec![0u8; 1 << 16];
    loop {
        match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if d.out_write(&buf[..n]).is_err() {
                    d.refuse(2, READ, &cannot);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => d.refuse(2, READ, &cannot),
        }
    }
    d.notice();
    done()
}

/// The batched read, one compact JSON line {namespace, items}, one item per asked key in the
/// asked order. Every key passes the key rule and the pattern first (the first failure refuses
/// with the one key form's line); presence is the exact stored spelling the walk of the keys'
/// common folder would list, read from the asked keys' own folders alone, the root's copy first,
/// then the fallback's; an absent key is an item marked missing, and a present key that cannot
/// be read refuses rc 2.
fn get_many(d: &mut Drv, ns: &[u8], keys: &[Vec<u8>]) -> i32 {
    d.store_data(b"store.get", ns);
    let mut pre: &[u8] = match keys[0].iter().rposition(|&c| c == b'/') {
        Some(i) => &keys[0][..i],
        None => b"",
    };
    for k in keys {
        while !pre.is_empty() && (!k.starts_with(pre) || k.get(pre.len()) != Some(&b'/')) {
            pre = match pre.iter().rposition(|&c| c == b'/') {
                Some(i) => &pre[..i],
                None => b"",
            };
        }
    }
    let pre = if pre.is_empty() {
        Vec::new()
    } else {
        q(&[pre, b"/"])
    };
    let root = d.list_asked(&d.root_dir(), &pre, keys);
    let fb = if d.sd.fallback.is_empty() {
        Default::default()
    } else {
        d.list_asked(&d.fallback_dir(), &pre, keys)
    };
    let mut man: Vec<(&Vec<u8>, Option<Vec<u8>>)> = Vec::new();
    for k in keys {
        let path = if root.contains(k) {
            Some(d.path(k))
        } else if fb.contains(k) {
            d.fb_served = true;
            Some(q(&[&d.fallback_dir(), b"/", k, &d.sd.suffix]))
        } else {
            None
        };
        man.push((k, path));
    }
    let cannot = |k: &[u8]| q(&[b"cannot read key '", k, b"' in namespace '", ns, b"'"]);
    for (k, p) in &man {
        if let Some(p) = p {
            if !is_file(p) || !readable(p) {
                d.refuse(2, READ, &cannot(k));
            }
        }
    }
    let mut o = q(&[b"{\"namespace\":\"", &pack_value(ns), b"\",\"items\":["]);
    for (i, (k, p)) in man.iter().enumerate() {
        if i > 0 {
            o.push(b',');
        }
        o.extend_from_slice(&q(&[b"{\"key\":\"", &pack_value(k), b"\","]));
        let Some(p) = p else {
            o.extend_from_slice(b"\"missing\":true}");
            continue;
        };
        let Ok(v) = fs::read(path_of(p)) else {
            d.refuse(2, READ, &cannot(k))
        };
        if v.contains(&0) {
            o.extend_from_slice(&q(&[b"\"value_b64\":\"", &b64(&v), b"\"}"]));
        } else {
            o.extend_from_slice(&q(&[b"\"value\":\"", &pack_value(&v), b"\"}"]));
        }
    }
    o.extend_from_slice(b"]}\n");
    d.answer(&o);
    d.notice();
    done()
}

/// The scan's items from one listing: each key resolved as a read resolves it, a key gone or no
/// regular file skipped; Err names the first key whose value could not be read.
fn scan_items(d: &mut Drv) -> Result<Vec<u8>, Vec<u8>> {
    let keys = d.list_keys(b"", false, true);
    let mut o = Vec::new();
    for k in &keys {
        let Some(p) = d.read_path(k) else { continue };
        if !is_file(&p) {
            continue;
        }
        let Ok(v) = fs::read(path_of(&p)) else {
            return Err(k.clone());
        };
        if !o.is_empty() {
            o.push(b',');
        }
        o.extend_from_slice(&q(&[
            b"{\"key\":\"",
            &esc(k),
            b"\",\"value_b64\":\"",
            &b64(&v),
            b"\"}",
        ]));
    }
    Ok(o)
}

/// Every key the module pattern admits with its raw value in base64, bytewise, one compact JSON
/// answer: the root's keys as the listing walk reads them, then each key only the fallback root
/// lists resolved as a read resolves it. When a value cannot be read (one written or removed
/// while the scan read, or unreadable), the scan is read again from a fresh listing, which skips
/// a key gone since and refuses rc 2 naming the first value it still cannot read; nothing is
/// printed then.
pub(crate) fn scan(d: &mut Drv, a: &[Vec<u8>]) -> i32 {
    d.fname = b"store.scan".to_vec();
    if a.len() != 1 {
        d.refuse(1, INVALID, b"store.scan takes one argument, the namespace");
    }
    let ns = &a[0];
    d.store_data(b"store.scan", ns);
    d.cache_listings();
    let items = match scan_items(d) {
        Ok(items) => items,
        Err(_) => {
            d.cache_listings();
            d.fb_served = false;
            scan_items(d).unwrap_or_else(|k| {
                d.refuse(
                    2,
                    READ,
                    &q(&[b"cannot read key '", &k, b"' in namespace '", ns, b"'"]),
                )
            })
        }
    };
    d.answer(&q(&[
        b"{\"namespace\":\"",
        &esc(ns),
        b"\",\"items\":[",
        &items,
        b"]}\n",
    ]));
    d.notice();
    done()
}

/// The lock folder rule a writer takes, read without a write: held while a writer holds the
/// namespace's lock (a pid-less lock counts as held, a lock whose pid is gone does not).
fn lock_held(d: &Drv) -> bool {
    let mut t = q(&[&d.ws, b"/.contexture/tmp"]);
    if !(is_dir(&t) && writable(&t)) {
        let mut base = crate::sys::env_bytes("TMPDIR");
        if base.is_empty() {
            base = b"/tmp".to_vec();
        }
        t = q(&[&base, b"/contexture-", &crate::sys::env_bytes("USER")]);
    }
    let lock = q(&[&t, b"/locks/store-", &d.sd.ns, b".lock"]);
    if !is_dir(&lock) {
        return false;
    }
    let pid = pid_of(&lock);
    if pid.is_empty() || !pid.iter().all(u8::is_ascii_digit) {
        return true;
    }
    crate::sys::alive_lock(&pid, &lock)
}

/// The lock's holder pid as cat reads it, its trailing newlines dropped.
pub(crate) fn pid_of(lock: &[u8]) -> Vec<u8> {
    let mut b = fs::read(path_of(&q(&[lock, b"/pid"]))).unwrap_or_default();
    while b.last() == Some(&b'\n') {
        b.pop();
    }
    b
}

/// The plain facts line of one namespace's store, never a write or a verdict: whether either root
/// is made, readable/searchable, writable, holds an admitted key, and whether the namespace lock
/// is held. The resolver's front door turns them into the state, detail sentence, and store
/// presence.
fn facts_line(d: &mut Drv, call: &[u8], ns: &[u8]) -> Vec<u8> {
    d.store_data(call, ns);
    let mut roots = vec![d.root_dir()];
    if !d.sd.fallback.is_empty() {
        roots.push(d.fallback_dir());
    }
    let (mut made, mut unread, mut unwrite) = (false, false, false);
    for r in &roots {
        if !is_dir(r) {
            continue;
        }
        made = true;
        if !readable(r) || !searchable(r) {
            unread = true;
        } else if !writable(r) {
            unwrite = true;
        }
    }
    let keyfacts = KeyFacts {
        suffix: d.sd.suffix.clone(),
        pattern: d.sd.keypat.clone(),
    };
    let present = made && !unread && d.has_key(&keyfacts);
    let locked = made && !unread && !unwrite && lock_held(d);
    q(&[
        b"{\"driver\":\"",
        &esc(&d.name),
        b"\",\"namespace\":\"",
        &esc(ns),
        b"\",\"made\":",
        if made { b"true" } else { b"false" },
        b",\"readable\":",
        if !unread { b"true" } else { b"false" },
        b",\"writable\":",
        if !unwrite { b"true" } else { b"false" },
        b",\"present\":",
        if present { b"true" } else { b"false" },
        b",\"locked\":",
        if locked { b"true" } else { b"false" },
        b"}\n",
    ])
}

/// storage.health <namespace>: the plain facts of the named namespace's store, never a write or
/// a verdict.
pub(crate) fn health(d: &mut Drv, ns: &[u8]) -> i32 {
    let o = facts_line(d, b"storage.health", ns);
    d.answer(&o);
    done()
}

/// storage.healths <namespace>...: one plain facts line per asked namespace, in the asked order,
/// never a write or a verdict; the resolver's freeze drain asks every declared namespace in one
/// call per round.
pub(crate) fn healths(d: &mut Drv, names: &[Vec<u8>]) -> i32 {
    let mut o = Vec::new();
    for ns in names {
        o.extend_from_slice(&facts_line(d, b"storage.healths", ns));
    }
    d.answer(&o);
    done()
}

/// The one compact JSON line storage.place answers: the namespace and the declared root in
/// effect, the folder the driver keeps the namespace's files under.
pub(crate) fn place_line(ns: &[u8], root: &[u8]) -> Vec<u8> {
    q(&[
        b"{\"namespace\":\"",
        &esc(ns),
        b"\",\"root\":\"",
        &esc(root),
        b"\"}\n",
    ])
}

/// storage.place <namespace>: the namespace's declared root in effect from the driver's own raw
/// declaration facts, never a write, a lock, a recovery, or a declaration refusal; the front
/// door validates the argument and the declaration before any driver runs.
pub(crate) fn place(d: &mut Drv, ns: &[u8]) -> i32 {
    d.store_data(b"storage.place", ns);
    let o = place_line(ns, &d.sd.root);
    d.answer(&o);
    done()
}

impl Drv {
    pub fn out_write(&mut self, b: &[u8]) -> std::io::Result<()> {
        if self.out.is_none() {
            self.out = Some(crate::sys::stdout_writer()?);
        }
        match self.out.as_mut() {
            Some(w) => w.write_all(b),
            None => Ok(()),
        }
    }
}

use std::io::Write;
