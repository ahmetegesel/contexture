//! storage.leftovers and storage.sweep: what a namespace's roots hold beyond the documents its
//! declaration names, read by one walk of each root, and the sweep that moves those leftovers
//! into a stamped backup (or removes them), batch by batch under the namespace lock, a guard
//! before each batch stopping at a document.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::time::Duration;

use super::walk::entries;
use super::{esc, q, Drv, End, INVALID, READ, WRITE};
use crate::keyrule::{admits, pattern_admits, segments, whole_prefix_ok};
use crate::sys::{
    copy_tree, exists, is_dir, is_file, is_link, lstat, mkdir_p, readable, remove_tree_with,
    replace_with, searchable, CROSS_VOLUME,
};
use ctx_core::store_rule::key::{key_admits_for, reserved_area};
use ctx_core::store_rule::KeyFacts;

/// The shadowed-folder counts: the ancestor folders and their byte totals.
type Counts<'a> = (HashMap<&'a [u8], u64>, HashMap<&'a [u8], u64>);

/// The eight seen-folder sets of the one walk.
type Sets<'a> = (
    HashSet<&'a [u8]>,
    HashSet<&'a [u8]>,
    HashSet<&'a [u8]>,
    HashSet<&'a [u8]>,
    HashSet<&'a [u8]>,
    HashSet<&'a [u8]>,
    HashSet<&'a [u8]>,
    HashSet<&'a [u8]>,
);

const SCRATCH_FAILED: &[u8] = b"cannot write the driver's scratch file";
const SW_BATCH: usize = 1000;
const SW_WEIGHT: u64 = 4000;

fn sw_move(from: &[u8], to: &[u8], budget: Duration, cap: Duration) -> bool {
    match replace_with(from, to, budget, cap) {
        Ok(()) => true,
        Err(e) if e.raw_os_error() == Some(CROSS_VOLUME) => {
            copy_tree(from, to) && remove_tree_with(from, budget, cap)
        }
        Err(_) => false,
    }
}

fn parent(p: &[u8]) -> &[u8] {
    match p.iter().rposition(|&c| c == b'/') {
        Some(i) => &p[..i],
        None => b"",
    }
}

fn base(p: &[u8]) -> &[u8] {
    match p.iter().rposition(|&c| c == b'/') {
        Some(i) => &p[i + 1..],
        None => p,
    }
}

/// The folders above a path, its own parent first, the root ("") never among them.
fn ancestors(p: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut q = parent(p);
    while !q.is_empty() {
        out.push(q);
        q = parent(q);
    }
    out
}

/// A walk's typed listing: each entry's type (d, f, l, o) and path relative to the root folder,
/// the parent folder of each name holding a newline (pruned, never listed), and each regular
/// file's size.
#[derive(Default)]
struct Listing {
    tt: Vec<u8>,
    tp: Vec<Vec<u8>>,
    np: Vec<Vec<u8>>,
    sz: HashMap<Vec<u8>, u64>,
}

/// find <start> from inside <dir>, depth first in read order, symbolic links never followed: a
/// name holding a newline pruned and its parent noted, the reserved `_decl` and `_trace` top
/// folders of a root skipped whole, every other entry typed, each regular file sized when it can
/// be read. The start "." itself is not listed.
fn walk(dir: &[u8], starts: &[Vec<u8>], l: &mut Listing) {
    fn visit(dir: &[u8], rel: &[u8], top: bool, t: fs::FileType, l: &mut Listing) {
        let full = if rel.is_empty() {
            dir.to_vec()
        } else {
            q(&[dir, b"/", rel])
        };
        if !rel.is_empty() {
            let kind = if t.is_dir() {
                b'd'
            } else if t.is_file() {
                b'f'
            } else if t.is_symlink() {
                b'l'
            } else {
                b'o'
            };
            l.tt.push(kind);
            l.tp.push(rel.to_vec());
            if kind == b'f' && readable(&full) {
                l.sz.insert(rel.to_vec(), lstat(&full).map(|m| m.len()).unwrap_or(0));
            }
        }
        if !t.is_dir() {
            return;
        }
        for (n, ct) in entries(&full) {
            if top && reserved_area(&n).is_some() {
                continue;
            }
            let r = if rel.is_empty() {
                n.clone()
            } else {
                q(&[rel, b"/", &n])
            };
            if n.contains(&b'\n') {
                l.np.push(rel.to_vec());
                continue;
            }
            visit(dir, &r, false, ct, l);
        }
    }
    for s in starts {
        let full = if s.is_empty() {
            dir.to_vec()
        } else {
            q(&[dir, b"/", s])
        };
        if let Some(m) = lstat(&full) {
            visit(dir, s, s.is_empty(), m.file_type(), l);
        }
    }
}

/// The bytes of the regular files at or below the start whose path holds a newline, the
/// reserved top folders of a root skipped whole.
fn newline_bytes(dir: &[u8], start: &[u8]) -> u64 {
    fn visit(full: &[u8], nl: bool, top: bool, sum: &mut u64) {
        let Some(m) = lstat(full) else { return };
        if m.file_type().is_file() {
            if nl && readable(full) {
                *sum += m.len();
            }
            return;
        }
        if m.file_type().is_dir() {
            for (n, _) in entries(full) {
                if top && reserved_area(&n).is_some() {
                    continue;
                }
                visit(&q(&[full, b"/", &n]), nl || n.contains(&b'\n'), false, sum);
            }
        }
    }
    let mut sum = 0;
    visit(
        &if start.is_empty() {
            dir.to_vec()
        } else {
            q(&[dir, b"/", start])
        },
        false,
        start.is_empty(),
        &mut sum,
    );
    sum
}

/// The pattern reading a walk shares with the guard: whether the namespace's pattern admits a
/// path as a key through the core key predicate, whether the key rule refuses a path the
/// pattern's shape admits, and whether a key is a document (a pattern of the document rules or
/// the unsearched lines names it; a namespace declaring none counts every key a document). The
/// posix-only leftovers and sweep methods name the reserved-aware core predicate call and the
/// document-pattern and prefix reads as their shared classifier exception here.
struct Pat {
    facts: KeyFacts,
    docs: Vec<Vec<Vec<u8>>>,
}

/// A stored path stripped of the namespace's suffix: the raw key, or none when no suffix ends it.
fn strip_suffix<'a>(rel: &'a [u8], sfx: &[u8]) -> Option<&'a [u8]> {
    if sfx.is_empty() {
        Some(rel)
    } else if rel.len() < sfx.len() || !rel.ends_with(sfx) {
        None
    } else {
        Some(&rel[..rel.len() - sfx.len()])
    }
}

impl Pat {
    fn new(d: &Drv<'_>) -> Self {
        let mut docs = Vec::new();
        for line in d.sd.docs.split(|&c| c == b'\n') {
            let f: Vec<&[u8]> = line.split(|&c| c == b'\t').collect();
            let pat = if f[0] == b"@unsearched" {
                f.get(1).copied().unwrap_or_default()
            } else if !f[0].is_empty() && f[0][0] != b'@' {
                f[0]
            } else {
                continue;
            };
            if !pat.is_empty() {
                docs.push(segments(pat).into_iter().map(|s| s.to_vec()).collect());
            }
        }
        Pat {
            facts: KeyFacts {
                suffix: d.sd.suffix.clone(),
                pattern: d.sd.keypat.clone(),
            },
            docs,
        }
    }

    fn admit(&self, p: &[u8]) -> Option<Vec<u8>> {
        let key = strip_suffix(p, &self.facts.suffix)?;
        key_admits_for(&self.facts, key, false)
            .is_ok()
            .then(|| key.to_vec())
    }

    fn refused(&self, p: &[u8]) -> bool {
        let Some(key) = strip_suffix(p, &self.facts.suffix) else {
            return false;
        };
        if key.is_empty() || self.facts.pattern.is_empty() {
            return false;
        }
        let k = segments(key);
        if k.iter().any(|s| s.is_empty() || s[0] == b'.') {
            return false;
        }
        if !pattern_admits(&self.facts.pattern, key) {
            return false;
        }
        key_admits_for(&self.facts, key, false).is_err()
    }

    fn isdoc(&self, key: &[u8]) -> bool {
        if self.docs.is_empty() {
            return true;
        }
        let ks = segments(key);
        self.docs.iter().any(|ds| admits(ds, &ks))
    }
}

fn lockname(nm: &[u8]) -> bool {
    nm.ends_with(b".lock")
}

/// A killed writer's temp: .<key file name>XXXXXX, or the older <key file name>.XXXXXX.
fn tempname(nm: &[u8], sfx: &[u8]) -> bool {
    let (l, ls) = (nm.len(), sfx.len());
    if l < ls + 8 || !nm[l - 6..].iter().all(u8::is_ascii_alphanumeric) {
        return false;
    }
    if nm[0] == b'.' {
        return &nm[l - 6 - ls..l - 6] == sfx;
    }
    nm[l - 7] == b'.' && &nm[l - 7 - ls..l - 7] == sfx
}

const KINDS: [&str; 11] = [
    "stray_files",
    "nonkey_folders",
    "empty_folders",
    "links",
    "special_files",
    "unreadable_folders",
    "remnants",
    "shadowed_keys",
    "outside_keys",
    "refused_keys",
    "newline_names",
];

/// One planned act of the sweep: its kind, the entries it counts, their bytes, the key folders
/// holding no document it clears, the walk entries it covers, its type, and its path.
#[derive(Clone)]
struct Item {
    kind: &'static str,
    n: u64,
    e: u64,
    w: u64,
    t: u8,
    p: Vec<u8>,
}

struct Plan {
    json: Vec<u8>,
    walked: bool,
    items: Vec<Item>,
    keys: Vec<Vec<u8>>,
    /// the walk's kinds JSON body and its emptied and left counts, for the sweep's answer
    kinds: Vec<u8>,
    left: u64,
    newlines: u64,
}

struct Opts<'a> {
    shadow: Option<&'a HashSet<Vec<u8>>>,
    sweep: bool,
    start: Vec<u8>,
    ctx: Vec<Vec<u8>>,
    loose: bool,
}

/// One root of the walk as its JSON object: absent, link, unreadable, or walked; Err carries a
/// symbolic link's key path when the sweep's plan holds an item that is, or holds, one at a
/// document's key path.
fn lo_root(d: &Drv<'_>, dir: &[u8], o: &Opts<'_>) -> Result<Plan, Vec<u8>> {
    let none = |s: &[u8]| Plan {
        json: s.to_vec(),
        walked: false,
        items: Vec::new(),
        keys: Vec::new(),
        kinds: Vec::new(),
        left: 0,
        newlines: 0,
    };
    if is_link(dir) {
        return Ok(none(b"{\"state\":\"link\"}"));
    }
    if !is_dir(dir) {
        return Ok(none(b"{\"state\":\"absent\"}"));
    }
    if !(readable(dir) && searchable(dir)) {
        return Ok(none(b"{\"state\":\"unreadable\"}"));
    }
    let mut reach = true;
    if !o.start.is_empty() {
        let segs: Vec<&[u8]> = o.start.split(|&c| c == b'/').collect();
        let mut a: Vec<u8> = Vec::new();
        for seg in &segs[..segs.len() - 1] {
            a = if a.is_empty() {
                seg.to_vec()
            } else {
                q(&[&a, b"/", seg])
            };
            let p = q(&[dir, b"/", &a]);
            if is_link(&p) || !is_dir(&p) {
                reach = false;
                break;
            }
        }
    }
    let mut l = Listing::default();
    if reach {
        walk(dir, std::slice::from_ref(&o.start), &mut l);
    }
    let mut kids: HashMap<&[u8], u64> = HashMap::new();
    for p in &l.tp {
        *kids.entry(parent(p)).or_insert(0) += 1;
    }
    for p in &l.np {
        *kids.entry(p.as_slice()).or_insert(0) += 1;
    }
    let mut unr: HashSet<Vec<u8>> = HashSet::new();
    for (i, p) in l.tp.iter().enumerate() {
        if l.tt[i] == b'd' && !kids.contains_key(p.as_slice()) {
            let full = q(&[dir, b"/", p]);
            if !(readable(&full) && searchable(&full)) {
                unr.insert(p.clone());
            }
        }
    }
    let nlb = if l.np.is_empty() {
        0
    } else {
        newline_bytes(dir, &o.start)
    };
    let pat = Pat::new(d);

    let mut uc: HashSet<&[u8]> = HashSet::new();
    for u in &unr {
        uc.extend(ancestors(u));
    }
    for n in &l.np {
        if !n.is_empty() {
            uc.insert(n);
            uc.extend(ancestors(n));
        }
    }
    let mut hk: HashSet<&[u8]> = o
        .ctx
        .iter()
        .filter(|c| !c.is_empty())
        .map(|c| c.as_slice())
        .collect();
    let (mut desc, mut by): Counts<'_> = (HashMap::new(), HashMap::new());
    let (mut dp, mut hdp, mut hold, mut rk, mut sh, mut key, mut hd, mut out): Sets<'_> =
        Default::default();
    let mut keys_out: Vec<Vec<u8>> = Vec::new();
    let (mut nk, mut nd) = (0u64, 0u64);
    let shadowed = |k: &[u8]| o.shadow.is_some_and(|s| s.contains(k));
    for (i, p) in l.tp.iter().enumerate() {
        let t = l.tt[i];
        let top = p.split(|&c| c == b'/').next().unwrap_or(p);
        if reserved_area(top).is_some() {
            continue;
        }
        let up = ancestors(p);
        for a in &up {
            *desc.entry(a).or_insert(0) += 1;
        }
        if o.sweep && t == b'l' {
            if let Some(k) = pat.admit(p) {
                if pat.isdoc(&k) && !shadowed(&k) {
                    dp.insert(p);
                    hdp.extend(up.iter().copied());
                }
            }
        }
        if t == b'd' {
            continue;
        }
        hold.extend(up.iter().copied());
        if t != b'f' {
            continue;
        }
        let size = l.sz.get(p).copied().unwrap_or(0);
        for a in &up {
            *by.entry(a).or_insert(0) += size;
        }
        let Some(k) = pat.admit(p) else {
            if !o.loose && pat.refused(p) {
                rk.insert(p);
                hk.extend(up.iter().copied());
            }
            continue;
        };
        hk.extend(up.iter().copied());
        if shadowed(&k) {
            sh.insert(p);
            continue;
        }
        key.insert(p);
        nk += 1;
        if pat.isdoc(&k) {
            nd += 1;
            hd.extend(up.iter().copied());
        } else {
            out.insert(p);
        }
        keys_out.push(k);
    }
    let mut coll: HashSet<&[u8]> = HashSet::new();
    if o.sweep && !o.loose {
        for (i, p) in l.tp.iter().enumerate() {
            if l.tt[i] == b'd'
                && hk.contains(p.as_slice())
                && !hd.contains(p.as_slice())
                && !uc.contains(p.as_slice())
            {
                coll.insert(p);
            }
        }
    }
    let topc = |p: &[u8]| -> Vec<u8> {
        let mut c = p;
        while coll.contains(parent(c)) {
            c = parent(c);
        }
        c.to_vec()
    };
    let mut c: HashMap<&str, (u64, u64)> = HashMap::new();
    let (mut ne, mut left) = (0u64, 0u64);
    let mut emp: HashMap<Vec<u8>, u64> = HashMap::new();
    let mut cn: HashMap<Vec<u8>, (u64, u64)> = HashMap::new();
    let mut ct: Vec<&[u8]> = Vec::new();
    let mut items: Vec<Item> = Vec::new();
    let mut blocked: Option<Vec<u8>> = None;
    let mut item =
        |items: &mut Vec<Item>, kind: &'static str, n: u64, e: u64, w: u64, t: u8, p: &[u8]| {
            if blocked.is_none() && (dp.contains(p) || hdp.contains(p)) {
                let link = if dp.contains(p) {
                    Some(p.to_vec())
                } else {
                    l.tp.iter()
                        .find(|q| {
                            let q = q.as_slice();
                            dp.contains(q)
                                && (q == p || (q.starts_with(p) && q.get(p.len()) == Some(&b'/')))
                        })
                        .cloned()
                };
                blocked = Some(link.unwrap_or_else(|| p.to_vec()));
            }
            items.push(Item {
                kind,
                n,
                e,
                w,
                t,
                p: p.to_vec(),
            });
        };
    for (i, p) in l.tp.iter().enumerate() {
        let (t, p) = (l.tt[i], p.as_slice());
        let pa = parent(p);
        if reserved_area(p.split(|&c| c == b'/').next().unwrap_or(p)).is_some() {
            continue;
        }
        if !pa.is_empty() && !hk.contains(pa) && !uc.contains(pa) {
            continue;
        }
        if o.loose && !pa.is_empty() && hk.contains(p.split(|&c| c == b'/').next().unwrap_or(p)) {
            continue;
        }
        let nm = base(p);
        let size = l.sz.get(p).copied().unwrap_or(0);
        let (k, b): (&'static str, u64) = if t == b'd' {
            if hk.contains(p) {
                if coll.contains(p) {
                    ne += 1;
                    *emp.entry(topc(p)).or_insert(0) += 1;
                    if !coll.contains(pa) {
                        ct.push(p);
                    }
                }
                continue;
            }
            if uc.contains(p) {
                continue;
            }
            if unr.contains(p) {
                ("unreadable_folders", 0)
            } else if lockname(nm) {
                ("remnants", by.get(p).copied().unwrap_or(0))
            } else if hold.contains(p) {
                ("nonkey_folders", by.get(p).copied().unwrap_or(0))
            } else {
                ("empty_folders", 0)
            }
        } else if t == b'l' {
            ("links", 0)
        } else if t == b'o' {
            ("special_files", 0)
        } else if out.contains(p) {
            ("outside_keys", size)
        } else if key.contains(p) {
            continue;
        } else if sh.contains(p) {
            ("shadowed_keys", size)
        } else if lockname(nm) || tempname(nm, &pat.facts.suffix) {
            ("remnants", size)
        } else if rk.contains(p) {
            ("refused_keys", size)
        } else {
            ("stray_files", size)
        };
        if o.sweep && k == "unreadable_folders" {
            left += 1;
            continue;
        }
        let e = c.entry(k).or_insert((0, 0));
        e.0 += 1;
        e.1 += b;
        if !o.sweep {
            continue;
        }
        if coll.contains(pa) {
            let x = cn.entry(topc(pa)).or_insert((0, 0));
            x.0 += 1;
            x.1 += b;
        } else {
            let w = if t == b'd' {
                1 + desc.get(p).copied().unwrap_or(0)
            } else {
                1
            };
            item(&mut items, k, 1, 0, w, t, p);
        }
    }
    for p in ct {
        let (n, _) = cn.get(p).copied().unwrap_or((0, 0));
        item(
            &mut items,
            "folders_holding_no_document",
            n,
            emp.get(p).copied().unwrap_or(0),
            1 + desc.get(p).copied().unwrap_or(0),
            b'd',
            p,
        );
    }
    if let Some(path) = blocked {
        return Err(path);
    }
    // the items grouped by parent folder, the groups in the order their first item came
    let mut order: Vec<Vec<u8>> = Vec::new();
    let mut groups: HashMap<Vec<u8>, Vec<Item>> = HashMap::new();
    for it in items {
        let pa = parent(&it.p).to_vec();
        if !groups.contains_key(&pa) {
            order.push(pa.clone());
        }
        groups.entry(pa).or_default().push(it);
    }
    let items: Vec<Item> = order
        .into_iter()
        .flat_map(|g| groups.remove(&g).unwrap_or_default())
        .collect();
    let nn = l.np.len() as u64;
    let mut kinds = Vec::new();
    for (i, k) in KINDS.iter().enumerate() {
        let (cnt, b) = if *k == "newline_names" {
            (nn, nlb)
        } else {
            c.get(k).copied().unwrap_or((0, 0))
        };
        if i > 0 {
            kinds.push(b',');
        }
        kinds.extend_from_slice(
            format!("\"{}\":{{\"count\":{},\"bytes\":{}}}", k, cnt, b).as_bytes(),
        );
    }
    let json = if o.sweep {
        format!(
            "{{\"state\":\"walked\",\"kinds\":{{{}}},\"emptied\":{},\"left\":{}}}",
            String::from_utf8_lossy(&kinds),
            ne,
            left
        )
        .into_bytes()
    } else {
        let mut j = format!(
            "{{\"state\":\"walked\",\"entries\":{},\"keys\":{},\"documents\":{},\"kinds\":{{",
            l.tp.len() as u64 + nn,
            nk,
            nd
        )
        .into_bytes();
        j.extend_from_slice(&kinds);
        j.extend_from_slice(b"}}");
        j
    };
    Ok(Plan {
        json,
        walked: true,
        items,
        keys: keys_out,
        kinds,
        left,
        newlines: nn,
    })
}

impl Drv<'_> {
    fn lo_fail(&mut self, path: Vec<u8>, code: &str) -> End {
        self.refuse(
            2,
            code,
            &q(&[
                b"an entry the sweep would take is, or holds, a symbolic link at a document's key path '",
                &path,
                b"', which a read follows as the document, so it swept nothing (put the document in place of the link or remove the link first)",
            ]),
        )
    }
}

/// storage.leftovers <namespace>: a read only walk of each root, never a write, never a lock,
/// and no folder named in the answer.
pub(crate) fn leftovers(d: &mut Drv<'_>, ns: &[u8]) -> End {
    if let Err(e) = d.store_data(b"storage.leftovers", ns) {
        return e;
    }
    let base_opts = Opts {
        shadow: None,
        sweep: false,
        start: Vec::new(),
        ctx: Vec::new(),
        loose: false,
    };
    let r = match lo_root(d, &d.root_dir(), &base_opts) {
        Ok(p) => p,
        Err(path) => return d.lo_fail(path, READ),
    };
    let mut f = b"{\"state\":\"none\"}".to_vec();
    if !d.sd.fallback.is_empty() {
        let shadow: HashSet<Vec<u8>> = r.keys.iter().cloned().collect();
        let fo = Opts {
            shadow: Some(&shadow),
            ..base_opts
        };
        f = match lo_root(d, &d.fallback_dir(), &fo) {
            Ok(p) => p.json,
            Err(path) => return d.lo_fail(path, READ),
        };
    }
    let o = q(&[
        b"{\"driver\":\"",
        &esc(&d.name),
        b"\",\"namespace\":\"",
        &esc(&d.sd.ns),
        b"\",\"root\":",
        &r.json,
        b",\"fallback\":",
        &f,
        b"}\n",
    ]);
    if let Err(e) = d.answer(&o) {
        return e;
    }
    d.done()
}

struct Sweep {
    delete: bool,
    backup: Vec<u8>,
    done: u64,
    emptied: u64,
    held: bool,
}

impl Drv<'_> {
    fn sw_refuse(&mut self, s: &Sweep, msg: &[u8]) -> End {
        self.unlock();
        self.refuse(
            2,
            WRITE,
            &q(&[
                msg,
                b" (",
                s.done.to_string().as_bytes(),
                b" items swept before it)",
            ]),
        )
    }

    /// The document guard before a batch acts: a walk over the batch's paths, symbolic links
    /// never followed; a path at a document's key path, an item's own or one below it, stops
    /// the run, except in the fallback root a key the root still holds; so does a name holding
    /// a newline and a folder the guard can no longer read or enter.
    fn sw_guard(&mut self, s: &Sweep, label: &[u8], dir: &[u8], batch: &[Item]) -> Result<(), End> {
        if !searchable(dir) {
            return Err(self.sw_refuse(s, SCRATCH_FAILED));
        }
        let mut l = Listing::default();
        let starts: Vec<Vec<u8>> = batch.iter().map(|i| i.p.clone()).collect();
        walk(dir, &starts, &mut l);
        if !l.np.is_empty() {
            return Err(self.sw_refuse(
                s,
                b"a name holding a newline appeared in one of the items the sweep planned, so it stopped",
            ));
        }
        let mut kids: HashSet<&[u8]> = HashSet::new();
        for p in &l.tp {
            kids.insert(parent(p));
        }
        let pat = Pat::new(self);
        for (i, p) in l.tp.iter().enumerate() {
            let t = l.tt[i];
            if t == b'd' && !kids.contains(p.as_slice()) {
                let full = q(&[dir, b"/", p]);
                if !(readable(&full) && searchable(&full)) {
                    return Err(self.sw_refuse(
                        s,
                        b"one of the items the sweep planned holds a folder it can no longer read or enter, so it stopped",
                    ));
                }
            }
            if t == b'f' || t == b'l' {
                if let Some(k) = pat.admit(p) {
                    if pat.isdoc(&k) {
                        if label == b"fallback"
                            && is_file(&q(&[&self.root_dir(), b"/", &k, &self.sd.suffix]))
                        {
                            continue;
                        }
                        return Err(self.sw_refuse(
                            s,
                            b"one of the items the sweep planned is or holds a document, so it stopped",
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    /// One batch of a root's plan under the namespace lock the caller holds: each item
    /// re-checked (still there, of its planned type, and in a move its backup place free), the
    /// guard over every item, the acts, then the check that each item left its place.
    fn sw_batch(
        &mut self,
        s: &mut Sweep,
        label: &[u8],
        dir: &[u8],
        batch: &[Item],
    ) -> Result<(), End> {
        let name = |i: &Item| i.kind.replace('_', " ").into_bytes();
        for it in batch {
            let p = q(&[dir, b"/", &it.p]);
            let there = match it.t {
                b'd' => is_dir(&p) && !is_link(&p),
                b'f' => is_file(&p) && !is_link(&p),
                b'l' => is_link(&p),
                _ => exists(&p) && !is_link(&p) && !is_dir(&p) && !is_file(&p),
            };
            if !there {
                return Err(self.sw_refuse(
                    s,
                    &q(&[
                        b"one of the ",
                        &name(it),
                        b" the sweep planned is gone or changed, so it stopped",
                    ]),
                ));
            }
            let b = q(&[&s.backup, b"/", label, b"/", &it.p]);
            if !s.delete && (exists(&b) || is_link(&b)) {
                return Err(self.sw_refuse(
                    s,
                    &q(&[
                        b"the sweep's backup already holds the place of one of the ",
                        &name(it),
                    ]),
                ));
            }
        }
        self.sw_guard(s, label, dir, batch)?;
        if s.delete {
            let waits = self.waits;
            for it in batch {
                let p = q(&[dir, b"/", &it.p]);
                self.held.with(|_st| {
                    remove_tree_with(&p, waits.sharing_budget, waits.sharing_cap);
                });
            }
        } else {
            let mut made: Option<(Vec<u8>, bool)> = None;
            let waits = self.waits;
            for it in batch {
                let pa = parent(&it.p);
                let to = if pa.is_empty() {
                    q(&[&s.backup, b"/", label])
                } else {
                    q(&[&s.backup, b"/", label, b"/", pa])
                };
                if made.as_ref().is_none_or(|(m, _)| *m != to) {
                    let ok = self.held.with(|_st| mkdir_p(&to));
                    made = Some((to.clone(), ok));
                }
                if made.as_ref().is_some_and(|(_, ok)| *ok) {
                    let from = q(&[dir, b"/", &it.p]);
                    let dest = q(&[&to, b"/", base(&it.p)]);
                    self.held.with(|_st| {
                        sw_move(&from, &dest, waits.sharing_budget, waits.sharing_cap);
                    });
                }
            }
        }
        let mut fail: Option<Vec<u8>> = None;
        for it in batch {
            let p = q(&[dir, b"/", &it.p]);
            if exists(&p) || is_link(&p) {
                if fail.is_none() {
                    fail = Some(if s.delete {
                        q(&[b"the sweep could not remove one of the ", &name(it)])
                    } else {
                        let pa = parent(&it.p);
                        let bp = if pa.is_empty() {
                            q(&[&s.backup, b"/", label])
                        } else {
                            q(&[&s.backup, b"/", label, b"/", pa])
                        };
                        if is_dir(&bp) {
                            q(&[b"the sweep could not move one of the ", &name(it)])
                        } else {
                            q(&[
                                b"the sweep could not make its backup folder for one of the ",
                                &name(it),
                            ])
                        }
                    });
                }
                continue;
            }
            s.done += it.n;
            s.emptied += it.e;
        }
        if let Some(f) = fail {
            return Err(self.sw_refuse(s, &f));
        }
        Ok(())
    }

    /// The acts over one root's plan, in batches of at most SW_BATCH items and SW_WEIGHT walk
    /// entries, each under its own hold of the namespace lock, the sweep waiting `sweep_pause`
    /// with the lock released before every batch after the run's first.
    fn sw_root(
        &mut self,
        s: &mut Sweep,
        label: &[u8],
        dir: &[u8],
        items: &[Item],
    ) -> Result<(), End> {
        let mut batches: Vec<Vec<Item>> = Vec::new();
        let mut wb = 0u64;
        for it in items {
            let full = batches
                .last()
                .is_none_or(|b| b.len() >= SW_BATCH || (!b.is_empty() && wb + it.w > SW_WEIGHT));
            if full {
                batches.push(Vec::new());
                wb = 0;
            }
            if let Some(b) = batches.last_mut() {
                b.push(it.clone());
            }
            wb += it.w;
        }
        for b in &batches {
            if s.held {
                std::thread::sleep(self.waits.sweep_pause);
            }
            self.lock(&q(&[
                b" (",
                s.done.to_string().as_bytes(),
                b" items swept before it)",
            ]))?;
            self.sw_batch(s, label, dir, b)?;
            self.unlock();
            s.held = true;
        }
        Ok(())
    }
}

/// storage.sweep <namespace> [--dry-run] [--delete] [--stamp=<stamp>] [--prefix=<prefix> |
/// --loose]: every leftover of the namespace's roots moved into a stamped sweep folder under the
/// drawer's backups folder (or with --delete removed outright); a run plans under the namespace
/// lock, then acts in batches; --dry-run takes no lock, writes nothing, and answers exactly what
/// the run would do.
pub(crate) fn sweep(d: &mut Drv<'_>, a: &[Vec<u8>]) -> End {
    d.fname = b"storage.sweep".to_vec();
    if a.is_empty() {
        return d.refuse(1, INVALID, b"storage.sweep takes the namespace");
    }
    let ns = &a[0];
    let (mut dry, mut delete, mut loose) = (false, false, false);
    let (mut stamp, mut prefix): (Vec<u8>, Vec<u8>) = (Vec::new(), Vec::new());
    let mut seen = b" ".to_vec();
    for arg in &a[1..] {
        let flag = arg.split(|&c| c == b'=').next().unwrap_or(arg);
        let probe = q(&[b" ", flag, b" "]);
        if crate::sys::find(&seen, &probe).is_some() {
            return d.refuse(1, INVALID, &q(&[b"the flag '", flag, b"' is given twice"]));
        }
        seen = q(&[&seen, flag, b" "]);
        match arg.as_slice() {
            b"--dry-run" => dry = true,
            b"--delete" => delete = true,
            b"--loose" => loose = true,
            _ if arg.starts_with(b"--stamp=") => {
                stamp = arg[8..].to_vec();
                if stamp.is_empty()
                    || stamp[0] == b'-'
                    || !stamp
                        .iter()
                        .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
                {
                    return d.refuse(
                        1,
                        INVALID,
                        &q(&[
                            b"malformed stamp '",
                            &stamp,
                            b"' (letters, digits, underscore, and dash, not starting with a dash)",
                        ]),
                    );
                }
            }
            _ if arg.starts_with(b"--prefix=") => {
                prefix = arg[9..].to_vec();
                if !(prefix.ends_with(b"/") && whole_prefix_ok(&prefix, b"", false)) {
                    return d.refuse(
                        1,
                        INVALID,
                        &q(&[
                            b"malformed key prefix '",
                            &prefix,
                            b"' (whole key segments ending in a slash)",
                        ]),
                    );
                }
            }
            _ => return d.refuse(1, INVALID, &q(&[b"unknown argument '", arg, b"'"])),
        }
    }
    if !prefix.is_empty() && loose {
        return d.refuse(
            1,
            INVALID,
            b"--prefix and --loose name two scopes; give one or neither",
        );
    }
    if let Err(e) = d.store_data(b"storage.sweep", ns) {
        return e;
    }
    let mut roots = vec![d.sd.root.clone()];
    if !d.sd.fallback.is_empty() {
        roots.push(d.sd.fallback.clone());
    }
    for r in &roots {
        let rs = q(&[r, b"/"]);
        for k in [&b".contexture/backups/"[..], b".contexture/tmp/"] {
            if k.starts_with(&rs) {
                return d.refuse(
                    1,
                    INVALID,
                    &q(&[
                        b"a root of namespace '",
                        &d.sd.ns,
                        b"' holds the drawer's backups or scratch folder, so it cannot be swept",
                    ]),
                );
            }
        }
        if rs.starts_with(b".contexture/backups/") {
            return d.refuse(
                1,
                INVALID,
                &q(&[
                    b"a root of namespace '",
                    &d.sd.ns,
                    b"' lies in the drawer's backups folder, so it cannot be swept",
                ]),
            );
        }
    }
    let ans = crate::store_data::list(&d.ws);
    let (rc, list) = (ans.rc, ans.stdout);
    if rc != 0 {
        return d.refuse(
            2,
            READ,
            &q(&[b"the module declarations cannot be listed whole, so the sweep cannot rule out another namespace's root inside a root of namespace '", &d.sd.ns, b"'"]),
        );
    }
    let inside = |o: &[u8], r: &[u8]| {
        !r.is_empty() && !o.is_empty() && (o == r || o.starts_with(&q(&[r, b"/"])))
    };
    for row in list.split(|&c| c == b'\n').filter(|r| !r.is_empty()) {
        let f: Vec<&[u8]> = row.split(|&c| c == b'\t').collect();
        if f[0] == d.sd.ns.as_slice() {
            continue;
        }
        let placed: Vec<Vec<u8>> = if d.place.is_empty() {
            f[1..].iter().map(|o| o.to_vec()).collect()
        } else {
            f[1..].iter().map(|o| q(&[&d.place, b"/", o])).collect()
        };
        if placed
            .iter()
            .any(|o| inside(o, &d.sd.root) || inside(o, &d.sd.fallback))
        {
            return d.refuse(
                1,
                INVALID,
                &q(&[
                    b"a root of namespace '",
                    &d.sd.ns,
                    b"' holds the storage of namespace '",
                    f[0],
                    b"', so it cannot be swept",
                ]),
            );
        }
    }
    let mode: &[u8] = if delete { b"delete" } else { b"move" };
    if dry || delete {
        stamp.clear();
    } else if stamp.is_empty() {
        let when = (d.local_time)("%Y%m%d-%H%M%S");
        stamp = q(&[&when, b"-", &d.pid]);
    }
    let backup = q(&[
        &d.ws,
        b"/.contexture/backups/sweep-",
        &stamp,
        b"/",
        &d.sd.ns,
    ]);
    let (start, ctx) = match prefix.strip_suffix(b"/") {
        Some(top) => {
            let s: Vec<&[u8]> = top.split(|&c| c == b'/').collect();
            let ctx: Vec<Vec<u8>> = (1..s.len()).map(|i| s[..i].join(&b'/')).collect();
            (top.to_vec(), ctx)
        }
        None => (Vec::new(), Vec::new()),
    };
    if !dry {
        if let Err(e) = d.lock(b"") {
            return e;
        }
    }
    let ro = Opts {
        shadow: None,
        sweep: true,
        start: start.clone(),
        ctx: ctx.clone(),
        loose,
    };
    let rd = d.root_dir();
    let mut r = match lo_root(d, &rd, &ro) {
        Ok(p) => p,
        Err(path) => {
            d.unlock();
            return d.lo_fail(path, WRITE);
        }
    };
    let shadow: HashSet<Vec<u8>> = r.keys.iter().cloned().collect();
    let mut f: Option<Plan> = None;
    if !d.sd.fallback.is_empty() {
        let fo = Opts {
            shadow: Some(&shadow),
            sweep: true,
            start,
            ctx,
            loose,
        };
        match lo_root(d, &d.fallback_dir(), &fo) {
            Ok(p) => f = Some(p),
            Err(path) => {
                d.unlock();
                return d.lo_fail(path, WRITE);
            }
        }
    }
    d.unlock();
    let nl = r.newlines + f.as_ref().map_or(0, |p| p.newlines);
    if nl > 0 {
        let w = if nl == 1 {
            b"1 entry whose name holds a newline lies".to_vec()
        } else {
            q(&[
                nl.to_string().as_bytes(),
                b" entries whose names hold a newline lie",
            ])
        };
        return d.refuse(2, READ, &q(&[&w, b" in the sweep's reach, and the sweep never parses such a name, so it swept nothing (rename or remove each one first)"]));
    }
    if !dry {
        let mut s = Sweep {
            delete,
            backup,
            done: 0,
            emptied: 0,
            held: false,
        };
        let rewrite = |p: &mut Plan, emptied: u64| {
            p.json = format!(
                "{{\"state\":\"walked\",\"kinds\":{{{}}},\"emptied\":{},\"left\":{}}}",
                String::from_utf8_lossy(&p.kinds),
                emptied,
                p.left
            )
            .into_bytes();
        };
        if r.walked {
            let e = s.emptied;
            if let Err(err) = d.sw_root(&mut s, b"root", &rd, &r.items) {
                return err;
            }
            rewrite(&mut r, s.emptied - e);
        }
        if let Some(fp) = f.as_mut() {
            if fp.walked {
                let e = s.emptied;
                if let Err(err) = d.sw_root(&mut s, b"fallback", &d.fallback_dir(), &fp.items) {
                    return err;
                }
                rewrite(fp, s.emptied - e);
                if let Err(err) = d.lock(&q(&[
                    b" (",
                    s.done.to_string().as_bytes(),
                    b" items swept before it)",
                ])) {
                    return err;
                }
                d.fallback_drop();
                d.unlock();
            }
        }
        if s.done == 0 {
            stamp.clear();
        }
    }
    let fj = f.map_or(b"{\"state\":\"none\"}".to_vec(), |p| p.json);
    let stamp_json = if stamp.is_empty() {
        b"null".to_vec()
    } else {
        q(&[b"\"", &stamp, b"\""])
    };
    let o = q(&[
        b"{\"driver\":\"",
        &esc(&d.name),
        b"\",\"namespace\":\"",
        &esc(&d.sd.ns),
        b"\",\"mode\":\"",
        mode,
        b"\",\"dry_run\":",
        if dry { b"true" } else { b"false" },
        b",\"stamp\":",
        &stamp_json,
        b",\"root\":",
        &r.json,
        b",\"fallback\":",
        &fj,
        b"}\n",
    ]);
    if let Err(e) = d.answer(&o) {
        return e;
    }
    d.done()
}

#[cfg(test)]
mod tests {
    use super::{ancestors, lockname, tempname, Drv, End, Item, Sweep};
    use crate::posix::{Call, Nonce, Sd, Sink, Waits, Workspace};
    use crate::sys::{os_bytes, path_of, q};
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    fn fixed(_format: &str) -> Vec<u8> {
        b"20260101-000000".to_vec()
    }

    fn guard_driver(label: &str, docs: &[u8]) -> (Drv<'static>, PathBuf) {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let root_p = std::env::temp_dir().join(format!(
            "ctx-sweep-guard-{label}-{}-{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root_p);
        fs::create_dir_all(root_p.join(".contexture/notes/u")).expect("the guard scratch");
        let root = os_bytes(root_p.as_os_str());
        let args = Box::leak(Box::new(vec![b"storage.sweep".to_vec()]));
        let input: &'static mut dyn std::io::Read = Box::leak(Box::new(std::io::empty()));
        let call = Call {
            workspace: Ok(Workspace {
                root: root.clone(),
                drawer: q(&[&root, b"/.contexture"]),
                fallback_tmp: q(&[&root, b"/.contexture/tmp"]),
                waits: Waits::product(),
            }),
            name: b"posix".to_vec(),
            place: Vec::new(),
            args,
            input,
            help: false,
            move_token: Vec::new(),
            scratch_root: Vec::new(),
            stop: crate::stop::Stop::none(),
            pid: b"4242".to_vec(),
            start_token: None,
            nonce: Nonce::fixed(1),
            local_time: fixed,
            arm: None,
            out: Sink::capture(),
            err: Sink::capture(),
        };
        let mut d = Drv::new(call, Waits::product().lock);
        d.fname = b"storage.sweep".to_vec();
        d.sd = Sd {
            ns: b"notes".to_vec(),
            root: b".contexture/notes".to_vec(),
            suffix: b".md".to_vec(),
            keypat: b"<u>/<path...>".to_vec(),
            fallback: Vec::new(),
            docs: docs.to_vec(),
        };
        (d, root_p)
    }

    fn sweep_state(root: &[u8]) -> Sweep {
        Sweep {
            delete: false,
            backup: q(&[root, b"/.contexture/backups/sweep-t/notes"]),
            done: 0,
            emptied: 0,
            held: false,
        }
    }

    fn folder_item(p: &[u8]) -> Item {
        Item {
            kind: "nonkey_folders",
            n: 1,
            e: 0,
            w: 2,
            t: b'd',
            p: p.to_vec(),
        }
    }

    fn err_bytes(d: &mut Drv<'_>) -> Vec<u8> {
        std::mem::replace(&mut d.err, Sink::capture()).bytes()
    }

    #[test]
    fn remnant_names() {
        assert!(lockname(b".lock") && lockname(b"x.lock") && !lockname(b"lock"));
        assert!(tempname(b".k1.mdAb12Cd", b".md"));
        assert!(tempname(b"k1.md.Xy12Zw", b".md"));
        assert!(!tempname(b"k1.mdAb12Cd", b".md"));
        assert!(!tempname(b".k1.mdAb12C-", b".md"));
        assert!(!tempname(b".k1.txAb12Cd", b".md"));
        assert!(tempname(b".aAbc123", b""));
        assert!(!tempname(b".abc123", b""));
    }

    #[test]
    fn ancestors_stop_below_the_root() {
        assert_eq!(ancestors(b"a/b/c"), vec![&b"a/b"[..], b"a"]);
        assert!(ancestors(b"a").is_empty());
    }

    #[test]
    fn sw_guard_stops_at_a_document_in_a_planned_folder() {
        let (mut d, root_p) = guard_driver("doc", b"<u>/state\tstate\tentry\t-\n");
        let dir = q(&[&os_bytes(root_p.as_os_str()), b"/.contexture/notes"]);
        fs::write(path_of(&q(&[&dir, b"/u/state.md"])), b"doc\n").expect("the document");
        let s = sweep_state(&os_bytes(root_p.as_os_str()));
        let result = d.sw_guard(&s, b"root", &dir, &[folder_item(b"u")]);
        assert_eq!(result, Err(End(2)));
        assert_eq!(
            err_bytes(&mut d),
            b"storage.sweep: error: one of the items the sweep planned is or holds a document, so it stopped (0 items swept before it) (ERR_STORAGE_WRITE)\n".to_vec()
        );
        let _ = fs::remove_dir_all(&root_p);
    }

    #[test]
    fn sw_guard_allows_a_shadowed_fallback_document_the_root_still_holds() {
        let (mut d, root_p) = guard_driver("shadow", b"<u>/state\tstate\tentry\t-\n");
        let root = os_bytes(root_p.as_os_str());
        let dir = q(&[&root, b"/.contexture/notes"]);
        fs::write(path_of(&q(&[&dir, b"/u/state.md"])), b"doc\n").expect("the document");
        d.sd.fallback = b".contexture/legacy".to_vec();
        let fallback_dir = q(&[&root, b"/.contexture/legacy"]);
        fs::create_dir_all(path_of(&q(&[&fallback_dir, b"/u"]))).expect("the fallback root");
        fs::write(path_of(&q(&[&fallback_dir, b"/u/state.md"])), b"old\n").expect("the shadowed");
        let s = sweep_state(&root);
        let item = Item {
            kind: "shadowed_keys",
            n: 1,
            e: 0,
            w: 1,
            t: b'f',
            p: b"u/state.md".to_vec(),
        };
        assert_eq!(
            d.sw_guard(&s, b"root", &dir, std::slice::from_ref(&item)),
            Err(End(2))
        );
        assert!(d.sw_guard(&s, b"fallback", &fallback_dir, &[item]).is_ok());
        let _ = fs::remove_dir_all(&root_p);
    }

    #[cfg(unix)]
    #[test]
    fn sw_guard_stops_at_a_newline_name_in_a_planned_folder() {
        let (mut d, root_p) = guard_driver("newline", b"<u>/state\tstate\tentry\t-\n");
        let dir = q(&[&os_bytes(root_p.as_os_str()), b"/.contexture/notes"]);
        fs::write(path_of(&q(&[&dir, b"/u/a\nb"])), b"ab").expect("the newline name");
        let s = sweep_state(&os_bytes(root_p.as_os_str()));
        let result = d.sw_guard(&s, b"root", &dir, &[folder_item(b"u")]);
        assert_eq!(result, Err(End(2)));
        assert_eq!(
            err_bytes(&mut d),
            b"storage.sweep: error: a name holding a newline appeared in one of the items the sweep planned, so it stopped (0 items swept before it) (ERR_STORAGE_WRITE)\n".to_vec()
        );
        let _ = fs::remove_dir_all(&root_p);
    }
}
