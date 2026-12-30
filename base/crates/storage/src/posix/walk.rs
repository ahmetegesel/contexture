//! The walks the store functions share: a root's admitted keys, both roots together, a key's
//! exact stored spelling, and the folders on a set of keys' paths.

use std::collections::{HashMap, HashSet};
use std::fs;

use super::{q, Drv};
use crate::sys::{is_dir, lstat, names, path_of, searchable};
use ctx_core::store_rule::key::{key_admits_for, reserved_area};
use ctx_core::store_rule::KeyFacts;

/// A root's stored path, relative to the root, read as the raw key it holds: the suffix stripped
/// when the file carries it. The front door admits or refuses the key against the key rule and
/// the namespace pattern.
pub(crate) fn px_key(rel: &[u8], sfx: &[u8]) -> Option<Vec<u8>> {
    let key = if sfx.is_empty() {
        rel
    } else {
        if rel.len() < sfx.len() || !rel.ends_with(sfx) {
            return None;
        }
        &rel[..rel.len() - sfx.len()]
    };
    (!key.is_empty()).then(|| key.to_vec())
}

/// The entries one folder holds as a walk meets them, each with its own type (a symbolic
/// link never followed); none when the folder cannot be read, and none of its entries when it
/// cannot be searched (an entry's type cannot be read then).
pub(crate) fn entries(dir: &[u8]) -> Vec<(Vec<u8>, fs::FileType)> {
    let Ok(rd) = fs::read_dir(path_of(dir)) else {
        return Vec::new();
    };
    if !searchable(dir) {
        return Vec::new();
    }
    rd.filter_map(|e| e.ok())
        .filter_map(|e| {
            let t = e.file_type().ok()?;
            Some((crate::sys::os_bytes(&e.file_name()), t))
        })
        .collect()
}

/// find <start> -type f -print: every regular file at or below the start, depth first in read
/// order, a symbolic link (the start included) never followed; each path is handed on as the
/// lines it prints, so a name holding a newline reaches the reader as two lines. With
/// `skip_reserved`, the reserved `_decl` and `_trace` top folders of a namespace root are
/// skipped whole, so list, scan, and the health presence probe never see them. f answers false
/// to stop the walk.
fn files_skipping(start: &[u8], skip_reserved: bool, f: &mut dyn FnMut(&[u8]) -> bool) {
    fn emit(p: &[u8], f: &mut dyn FnMut(&[u8]) -> bool) -> bool {
        for line in p.split(|&c| c == b'\n') {
            if !f(line) {
                return false;
            }
        }
        true
    }
    fn visit(dir: &[u8], top: bool, skip_reserved: bool, f: &mut dyn FnMut(&[u8]) -> bool) -> bool {
        for (n, t) in entries(dir) {
            if top && skip_reserved && reserved_area(&n).is_some() {
                continue;
            }
            let p = q(&[dir, b"/", &n]);
            if t.is_file() {
                if !emit(&p, f) {
                    return false;
                }
            } else if t.is_dir() && !visit(&p, false, skip_reserved, f) {
                return false;
            }
        }
        true
    }
    match lstat(start) {
        Some(m) if m.file_type().is_file() => {
            emit(start, f);
        }
        Some(m) if m.file_type().is_dir() => {
            visit(start, true, skip_reserved, f);
        }
        _ => {}
    }
}

/// The path's folders under <dir>, each segment in its stored spelling at its own folder, so a
/// case twin of a folder is absent.
pub(crate) fn dir_exact(dir: &[u8], rest: &[u8]) -> bool {
    let mut d = dir.to_vec();
    for seg in rest.split(|&c| c == b'/') {
        if !names(&d).unwrap_or_default().iter().any(|n| n == seg) {
            return false;
        }
        d = q(&[&d, b"/", seg]);
        if !is_dir(&d) {
            return false;
        }
    }
    true
}

impl Drv<'_> {
    /// Every key under one root folder, bytewise, only those the module pattern admits and,
    /// with a prefix, those that start with it; a prefix ending on a slash starts the walk at
    /// that folder in its stored spelling (or answers nothing when the root holds no such
    /// folder, a case twin of it included). With first, the walk stops at its first admitted key.
    /// A normal listing skips the reserved `_decl` and `_trace` top folders whole, while a prefix
    /// inside one of those reserved areas serves its keys for the shared logic's record path.
    pub fn list_root(&self, dir: &[u8], prefix: &[u8], first: bool) -> Vec<Vec<u8>> {
        let mut keys = Vec::new();
        let keep_reserved = reserved_area(prefix).is_some();
        let mut scan = dir.to_vec();
        if let Some(sub) = prefix.strip_suffix(b"/") {
            let sp = q(&[dir, b"/", sub]);
            if !is_dir(&sp) || !dir_exact(dir, sub) {
                return keys;
            }
            scan = sp;
        }
        let lead = q(&[dir, b"/"]);
        let sfx = &self.sd.suffix;
        files_skipping(&scan, scan == dir && !keep_reserved, &mut |line| {
            let Some(rel) = line.strip_prefix(lead.as_slice()) else {
                return true;
            };
            let Some(k) = px_key(rel, sfx) else {
                return true;
            };
            if !prefix.is_empty() && !k.starts_with(prefix) {
                return true;
            }
            keys.push(k);
            !first
        });
        keys.sort();
        keys
    }

    /// Whether either root holds a stored module key the namespace's key rule and pattern
    /// admit, the plain presence fact of storage.health, stopping at the first. The reserved
    /// `_decl` and `_trace` areas are skipped by the walk and refused by the core predicate, so a
    /// namespace holding only reserved keys reads made true, present false.
    pub fn has_key(&self) -> bool {
        let facts = KeyFacts {
            suffix: self.sd.suffix.clone(),
            pattern: self.sd.keypat.clone(),
        };
        let probe = |dir: &[u8]| -> bool {
            if !is_dir(dir) {
                return false;
            }
            let lead = q(&[dir, b"/"]);
            let sfx = &self.sd.suffix;
            let mut found = false;
            files_skipping(dir, true, &mut |line| {
                let Some(rel) = line.strip_prefix(lead.as_slice()) else {
                    return true;
                };
                if let Some(k) = px_key(rel, sfx) {
                    if key_admits_for(&facts, &k, false).is_ok() {
                        found = true;
                        return false;
                    }
                }
                true
            });
            found
        };
        probe(&self.root_dir()) || (!self.sd.fallback.is_empty() && probe(&self.fallback_dir()))
    }

    /// Every key of the namespace, bytewise, the root's and the fallback root's together, each
    /// once; with mark, a key only the fallback holds marks the call as served from it.
    pub fn list_keys(&mut self, prefix: &[u8], first: bool, mark: bool) -> Vec<Vec<u8>> {
        let p = self.list_root(&self.root_dir(), prefix, first);
        if self.sd.fallback.is_empty() {
            return p;
        }
        let f = self.list_root(&self.fallback_dir(), prefix, first);
        let held: HashSet<&Vec<u8>> = p.iter().collect();
        if mark && f.iter().any(|k| !held.contains(k)) {
            self.fb_served = true;
        }
        let mut all: Vec<Vec<u8>> = p.iter().chain(f.iter()).cloned().collect();
        all.sort();
        all.dedup();
        all
    }

    /// The folder holds an entry of exactly this name; a folder that cannot be read holds none.
    fn has_name(&mut self, dir: &[u8], name: &[u8]) -> bool {
        let Some(c) = self.cache.as_mut() else {
            return names(dir).is_some_and(|n| n.iter().any(|e| e == name));
        };
        if !c.contains_key(dir) {
            c.insert(dir.to_vec(), names(dir).map(|n| n.into_iter().collect()));
        }
        c.get(dir)
            .is_some_and(|v| v.as_ref().is_some_and(|n| n.contains(name)))
    }

    /// Folder listings reused for the rest of the call: a read only walk asks one folder for
    /// many keys.
    pub fn cache_listings(&mut self) {
        self.cache = Some(HashMap::new());
    }

    /// The reused listings dropped: the next read asks each folder again.
    pub fn drop_listings(&mut self) {
        self.cache = None;
    }

    /// The exact key under one root folder (a case twin is absent): each path segment's stored
    /// spelling at its own folder, a symbolic link followed.
    pub fn exists_in(&mut self, dir: &[u8], key: &[u8]) -> bool {
        if !is_dir(dir) {
            return false;
        }
        let segs: Vec<&[u8]> = key.split(|&c| c == b'/').collect();
        let mut d = dir.to_vec();
        for (i, seg) in segs.iter().enumerate() {
            let last = i + 1 == segs.len();
            let name = if last {
                q(&[seg, &self.sd.suffix])
            } else {
                seg.to_vec()
            };
            let p = q(&[&d, b"/", &name]);
            if !crate::sys::exists(&p) {
                return false;
            }
            if !self.has_name(&d, &name) {
                return false;
            }
            if last {
                return true;
            }
            d = p;
            if !is_dir(&d) {
                return false;
            }
        }
        false
    }

    /// The exact key the store lists, in the root or the fallback root.
    pub fn key_exists(&mut self, key: &[u8]) -> bool {
        let r = self.root_dir();
        if self.exists_in(&r, key) {
            return true;
        }
        let f = self.fallback_dir();
        !self.sd.fallback.is_empty() && self.exists_in(&f, key)
    }

    /// The file a read of the key takes, the root's copy first, then the fallback's (which
    /// marks the call as served from it); none when neither root holds it.
    pub fn read_path(&mut self, key: &[u8]) -> Option<Vec<u8>> {
        let r = self.root_dir();
        if self.exists_in(&r, key) {
            return Some(self.path(key));
        }
        let f = self.fallback_dir();
        if !self.sd.fallback.is_empty() && self.exists_in(&f, key) {
            self.fb_served = true;
            return Some(q(&[&f, b"/", key, &self.sd.suffix]));
        }
        None
    }

    /// The keys of <keys> (each under <pre>, the key rule and the pattern already passed) the
    /// root folder holds as the walk of the prefix's folder would list them: each folder on the
    /// way a folder and the key a regular file, each in its stored spelling, a symbolic link
    /// never followed.
    pub fn list_asked(&self, dir: &[u8], pre: &[u8], keys: &[Vec<u8>]) -> HashSet<Vec<u8>> {
        let mut held = HashSet::new();
        if !is_dir(dir) {
            return held;
        }
        let mut scan = dir.to_vec();
        if let Some(sub) = pre.strip_suffix(b"/") {
            let sp = q(&[dir, b"/", sub]);
            if !is_dir(&sp) || !dir_exact(dir, sub) {
                return held;
            }
            scan = sp;
        }
        if crate::sys::is_link(&scan) || !searchable(&scan) {
            return held;
        }
        let mut listed: HashMap<Vec<u8>, Vec<(Vec<u8>, fs::FileType)>> = HashMap::new();
        for k in keys {
            let s: Vec<&[u8]> = k[pre.len()..].split(|&c| c == b'/').collect();
            let mut folder = Vec::new();
            let mut ok = true;
            for (i, seg) in s.iter().enumerate() {
                let last = i + 1 == s.len();
                let name = if last {
                    q(&[seg, &self.sd.suffix])
                } else {
                    seg.to_vec()
                };
                let at = if folder.is_empty() {
                    scan.clone()
                } else {
                    q(&[&scan, b"/", &folder])
                };
                let es = listed.entry(folder.clone()).or_insert_with(|| entries(&at));
                let hit = es.iter().find(|(n, _)| *n == name).map(|(_, t)| *t);
                match hit {
                    Some(t) if (last && t.is_file()) || (!last && t.is_dir()) => {}
                    _ => {
                        ok = false;
                        break;
                    }
                }
                if !last {
                    folder = if folder.is_empty() {
                        seg.to_vec()
                    } else {
                        q(&[&folder, b"/", seg])
                    };
                }
            }
            if ok {
                held.insert(k.clone());
            }
        }
        held
    }
}
