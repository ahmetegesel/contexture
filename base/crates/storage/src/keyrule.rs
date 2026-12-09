//! The key rule's pieces: the namespace token and the key pattern grammar a data file
//! declares (the placeholders a key segment takes).

/// The suffix cap: a 200 byte key segment, the suffix, and the write temp's 7 bytes fit a
/// 255 byte file name.
pub const SUFFIX_CAP: usize = 48;

fn lower_or_digit(c: u8) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit()
}

/// The namespace token, the module name rule: lowercase letters, digits, dot, underscore,
/// and dash, opening with a letter or a digit.
pub fn namespace_ok(s: &[u8]) -> bool {
    match s.first() {
        Some(&c) if lower_or_digit(c) => s
            .iter()
            .all(|&c| lower_or_digit(c) || matches!(c, b'.' | b'_' | b'-')),
        _ => false,
    }
}

fn placeholder_name(s: &[u8]) -> bool {
    match s.first() {
        Some(c) if c.is_ascii_alphabetic() => {
            s.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'_')
        }
        _ => false,
    }
}

/// `<name>`: one key segment.
pub fn is_placeholder(seg: &[u8]) -> bool {
    seg.len() >= 3
        && seg[0] == b'<'
        && seg[seg.len() - 1] == b'>'
        && placeholder_name(&seg[1..seg.len() - 1])
}

/// `<name...>`: the rest of a key, one or more segments.
pub fn is_multi_placeholder(seg: &[u8]) -> bool {
    seg.len() >= 6
        && seg[0] == b'<'
        && seg.ends_with(b"...>")
        && placeholder_name(&seg[1..seg.len() - 4])
}

/// A literal key segment of a document pattern: letters, digits, dot, underscore, dash.
fn literal_ok(seg: &[u8]) -> bool {
    !seg.is_empty()
        && seg
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
}

fn pattern_ok(k: &[u8], literals: bool) -> bool {
    if k.is_empty() {
        return false;
    }
    let segs: Vec<&[u8]> = k.split(|&c| c == b'/').collect();
    let n = segs.len();
    segs.iter().enumerate().all(|(i, seg)| {
        (i + 1 == n && is_multi_placeholder(seg))
            || is_placeholder(seg)
            || (literals && literal_ok(seg))
    })
}

/// A key pattern: a `<name>` placeholder per slash separated segment, the last optionally
/// `<name...>`.
pub fn key_pattern_ok(k: &[u8]) -> bool {
    pattern_ok(k, false)
}

/// A document or unsearched pattern: placeholders as a key pattern, or literal segments.
pub fn doc_pattern_ok(k: &[u8]) -> bool {
    pattern_ok(k, true)
}

/// A key pattern ending in a `<name...>` placeholder, read as the shell's `*'...>'`.
pub fn ends_multi(k: &[u8]) -> bool {
    k.ends_with(b"...>")
}

/// awk's split(s, p, "/"): no piece for an empty string, else every piece between slashes.
pub fn segments(s: &[u8]) -> Vec<&[u8]> {
    if s.is_empty() {
        return Vec::new();
    }
    s.split(|&c| c == b'/').collect()
}

/// One key segment: a letter or a digit, then letters, digits, dot, underscore, and dash, at
/// most 200 bytes.
pub fn seg_ok(s: &[u8]) -> bool {
    s.len() <= 200
        && match s.first() {
            Some(c) if c.is_ascii_alphanumeric() => s
                .iter()
                .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-')),
            _ => false,
        }
}

/// A segment Windows cannot store as a file name: one ending in a dot, or whose part before
/// its first dot is a reserved device name (con, prn, aux, nul, com0 to com9, lpt0 to lpt9) in
/// any letter case.
pub fn reserved(s: &[u8]) -> bool {
    if s.last() == Some(&b'.') {
        return true;
    }
    let base = match s.iter().position(|&c| c == b'.') {
        Some(i) => &s[..i],
        None => s,
    };
    let l = base.to_ascii_lowercase();
    matches!(l.as_slice(), b"con" | b"prn" | b"aux" | b"nul")
        || (l.len() == 4
            && (l.starts_with(b"com") || l.starts_with(b"lpt"))
            && l[3].is_ascii_digit())
}

/// The segment ends with the namespace's suffix (an empty suffix ends nothing).
pub fn ends_with_suffix(s: &[u8], sfx: &[u8]) -> bool {
    !sfx.is_empty() && s.ends_with(sfx)
}

/// The key pattern's last segment is a `<name...>` placeholder.
pub fn multi(pat: &[u8]) -> bool {
    segments(pat)
        .last()
        .is_some_and(|s| is_multi_placeholder(s))
}

/// A key against a key or document pattern, both split at their slashes: a `<name>`
/// placeholder takes one non empty segment, a final `<name...>` one or more, a literal segment
/// (a document pattern's) only itself; no pattern admits nothing.
pub fn admits<P: AsRef<[u8]>, K: AsRef<[u8]>>(p: &[P], k: &[K]) -> bool {
    let (m, n) = (p.len(), k.len());
    let Some(last) = p.last() else { return false };
    let multi = is_multi_placeholder(last.as_ref());
    if (multi && n < m) || (!multi && n != m) {
        return false;
    }
    let one = |p: &[u8], k: &[u8]| {
        if is_placeholder(p) {
            !k.is_empty()
        } else {
            p == k
        }
    };
    (0..m - 1).all(|i| one(p[i].as_ref(), k[i].as_ref()))
        && if multi {
            k[m - 1..].iter().all(|s| !s.as_ref().is_empty())
        } else {
            one(last.as_ref(), k[m - 1].as_ref())
        }
}

/// admits over an unsplit pattern and key.
pub fn pattern_admits(pat: &[u8], key: &[u8]) -> bool {
    admits(&segments(pat), &segments(key))
}

/// A key: one or more segments, at most 512 bytes; with multi no segment but the last ends
/// with the suffix, so no key's folder is another key's file.
pub fn key_ok(s: &[u8], sfx: &[u8], multi: bool) -> bool {
    if s.is_empty() || s.len() > 512 {
        return false;
    }
    let p = segments(s);
    let n = p.len();
    p.iter()
        .enumerate()
        .all(|(i, seg)| seg_ok(seg) && !(multi && i + 1 < n && ends_with_suffix(seg, sfx)))
}

/// A listing prefix: whole segments, then a part of one or a slash.
pub fn list_prefix_ok(s: &[u8], sfx: &[u8], multi: bool) -> bool {
    if s.is_empty() || s.len() > 512 {
        return false;
    }
    let p = segments(s);
    let n = p.len();
    p[..n - 1]
        .iter()
        .all(|seg| seg_ok(seg) && !(multi && ends_with_suffix(seg, sfx)))
        && (p[n - 1].is_empty() || seg_ok(p[n - 1]))
}

/// A whole segment prefix ending in a slash.
pub fn whole_prefix_ok(s: &[u8], sfx: &[u8], multi: bool) -> bool {
    if s.len() < 2 || s.len() > 512 || s.last() != Some(&b'/') {
        return false;
    }
    segments(&s[..s.len() - 1])
        .iter()
        .all(|seg| seg_ok(seg) && !(multi && ends_with_suffix(seg, sfx)))
}

/// The leading runs of a key with the segment each ends in: a, a/b, a/b/c.
fn runs(k: &[u8]) -> Vec<(&[u8], &[u8])> {
    let mut out = Vec::new();
    let mut end = 0;
    for (i, seg) in segments(k).into_iter().enumerate() {
        end += seg.len() + usize::from(i > 0);
        out.push((&k[..end], seg));
    }
    out
}

/// The refusal of one put against the fold set.
#[derive(Debug, PartialEq, Eq)]
pub enum PutRefusal {
    /// the put's leading run folds onto a stored run of another spelling: that stored run, the
    /// put's run, and whether the run is the whole key
    Twin {
        twin: Vec<u8>,
        at: Vec<u8>,
        whole: bool,
    },
    /// the put's new leading run ends in a segment Windows cannot store
    Reserved { seg: Vec<u8> },
}

/// The fold set of the live keys' leading runs under ASCII case, each fold keeping the first
/// spelling met and a count, and the runs ending in a reserved segment the live keys held as
/// the call began; a put whose leading run folds onto a stored run of another spelling, or whose
/// new run ends in a reserved segment, is found in one pass over the live list.
#[derive(Default)]
pub struct FoldSet {
    live: std::collections::HashSet<Vec<u8>>,
    run: std::collections::HashMap<Vec<u8>, Vec<u8>>,
    count: std::collections::HashMap<Vec<u8>, i64>,
    held: std::collections::HashSet<Vec<u8>>,
    /// the storage move's own call toward this driver: the reserved run test skipped
    pub moving: bool,
}

impl FoldSet {
    pub fn new(moving: bool) -> Self {
        FoldSet {
            moving,
            ..FoldSet::default()
        }
    }

    pub fn add(&mut self, k: &[u8]) {
        if !self.live.insert(k.to_vec()) {
            return;
        }
        for (r, _) in runs(k) {
            let f = r.to_ascii_lowercase();
            self.run.entry(f.clone()).or_insert_with(|| r.to_vec());
            *self.count.entry(f).or_insert(0) += 1;
        }
    }

    /// The key removed from the live set; false when it was not live.
    pub fn remove(&mut self, k: &[u8]) -> bool {
        if !self.live.remove(k) {
            return false;
        }
        for (r, _) in runs(k) {
            let f = r.to_ascii_lowercase();
            let c = self.count.entry(f.clone()).or_insert(0);
            *c -= 1;
            if *c <= 0 {
                self.count.remove(&f);
                self.run.remove(&f);
            }
        }
        true
    }

    fn twin(&self, k: &[u8]) -> Option<PutRefusal> {
        let rs = runs(k);
        let n = rs.len();
        for (i, (r, _)) in rs.into_iter().enumerate() {
            if let Some(stored) = self.run.get(&r.to_ascii_lowercase()) {
                if stored.as_slice() != r {
                    return Some(PutRefusal::Twin {
                        twin: stored.clone(),
                        at: r.to_vec(),
                        whole: i + 1 == n,
                    });
                }
            }
        }
        None
    }

    /// Each leading run of the live key that ends in a reserved segment, held as found.
    pub fn hold(&mut self, k: &[u8]) {
        for (r, seg) in runs(k) {
            if reserved(seg) {
                self.held.insert(r.to_vec());
            }
        }
    }

    /// The segment of the first leading run of the key ending in a reserved segment no live key
    /// held.
    pub fn new_reserved(&self, k: &[u8]) -> Option<Vec<u8>> {
        runs(k)
            .into_iter()
            .find(|(r, seg)| reserved(seg) && !self.held.contains(*r))
            .map(|(_, seg)| seg.to_vec())
    }

    /// One put against the fold set: a leading run twin first, then a new reserved run unless
    /// the storage move makes the call.
    pub fn put(&self, k: &[u8]) -> Option<PutRefusal> {
        if let Some(t) = self.twin(k) {
            return Some(t);
        }
        if !self.moving {
            if let Some(seg) = self.new_reserved(k) {
                return Some(PutRefusal::Reserved { seg });
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namespace_token() {
        for ok in [&b"unit"[..], b"a", b"0x", b"docs-pro", b"a.b_c-d", b"9"] {
            assert!(namespace_ok(ok), "{:?}", String::from_utf8_lossy(ok));
        }
        for bad in [
            &b""[..],
            b"-a",
            b".a",
            b"_a",
            b"Unit",
            b"a b",
            b"a/b",
            b"a\n",
            b"caf\xc3\xa9",
        ] {
            assert!(!namespace_ok(bad), "{:?}", String::from_utf8_lossy(bad));
        }
    }

    #[test]
    fn placeholders() {
        assert!(is_placeholder(b"<a>"));
        assert!(is_placeholder(b"<unit_1>"));
        assert!(!is_placeholder(b"<1a>"));
        assert!(!is_placeholder(b"<>"));
        assert!(!is_placeholder(b"<a-b>"));
        assert!(!is_placeholder(b"<a...>"));
        assert!(is_multi_placeholder(b"<rest...>"));
        assert!(!is_multi_placeholder(b"<...>"));
        assert!(!is_multi_placeholder(b"<a..>"));
    }

    #[test]
    fn one_check_admits_a_key_to_a_key_or_document_pattern() {
        assert!(pattern_admits(b"<unit>/<file>", b"u1/state"));
        assert!(!pattern_admits(b"<unit>/<file>", b"u1"));
        assert!(!pattern_admits(b"<unit>/<file>", b"u1/a/b"));
        assert!(pattern_admits(b"<a>/<rest...>", b"x/y"));
        assert!(pattern_admits(b"<a>/<rest...>", b"x/y/z"));
        assert!(!pattern_admits(b"<a>/<rest...>", b"x"));
        assert!(!pattern_admits(b"<a>/<rest...>", b"x//z"));
        assert!(pattern_admits(
            b"<unit>/lanes/<lane>/report",
            b"u1/lanes/l1/report"
        ));
        assert!(!pattern_admits(
            b"<unit>/lanes/<lane>/report",
            b"u1/lanes/l1/recipe"
        ));
        assert!(!pattern_admits(b"<a>", b""));
        assert!(!pattern_admits(b"", b"a"));
        assert!(admits(
            &[b"<a>".to_vec(), b"<b...>".to_vec()],
            &[&b"x"[..], b"y", b"z"]
        ));
    }

    #[test]
    fn key_patterns() {
        assert!(key_pattern_ok(b"<unit>/<file>"));
        assert!(key_pattern_ok(b"<path...>"));
        assert!(key_pattern_ok(b"<a>/<rest...>"));
        assert!(!key_pattern_ok(b""));
        assert!(!key_pattern_ok(b"<rest...>/<a>"));
        assert!(!key_pattern_ok(b"<a>/"));
        assert!(!key_pattern_ok(b"/<a>"));
        assert!(!key_pattern_ok(b"state/<a>"));
        assert!(doc_pattern_ok(b"<unit>/state.md"));
        assert!(doc_pattern_ok(b"<unit>/lanes/<lane>/<rest...>"));
        assert!(!doc_pattern_ok(b"<unit>/st ate"));
        assert!(!doc_pattern_ok(b"<unit>//x"));
        assert!(ends_multi(b"<a>/<b...>"));
        assert!(!ends_multi(b"<a>/<b>"));
    }

    #[test]
    fn the_key_rule() {
        let s200 = [b'a'; 200];
        let s201 = [b'a'; 201];
        assert!(seg_ok(&s200) && !seg_ok(&s201));
        for bad in [
            &b""[..],
            b".a",
            b"_a",
            b"-a",
            b"a b",
            b"a/b",
            b"caf\xc3\xa9",
        ] {
            assert!(!seg_ok(bad), "{:?}", String::from_utf8_lossy(bad));
        }
        assert!(key_ok(b"a/b.c_d-e/9", b"", false));
        assert!(
            !key_ok(b"", b"", false)
                && !key_ok(b"/a", b"", false)
                && !key_ok(b"a/", b"", false)
                && !key_ok(b"a//b", b"", false)
        );
        let k512 = [&s200[..], b"/", &s200[..], b"/", &[b'b'; 110][..]].concat();
        assert_eq!(k512.len(), 512);
        assert!(key_ok(&k512, b"", false) && !key_ok(&[&k512[..], b"c"].concat(), b"", false));
        assert!(
            !key_ok(b"a.md/b", b".md", true)
                && key_ok(b"a/b.md", b".md", true)
                && key_ok(b"a.md/b", b".md", false)
        );
        assert!(
            list_prefix_ok(b"a/", b"", false)
                && list_prefix_ok(b"a/b", b"", false)
                && !list_prefix_ok(b"a//", b"", false)
        );
        assert!(
            whole_prefix_ok(b"a/b/", b"", false)
                && !whole_prefix_ok(b"a/b", b"", false)
                && !whole_prefix_ok(b"/", b"", false)
        );
        assert!(multi(b"<a>/<b...>") && !multi(b"<a>/<b>") && !multi(b""));
    }

    #[test]
    fn the_reserved_name_matrix() {
        let names: Vec<String> = ["con", "prn", "aux", "nul"]
            .into_iter()
            .map(str::to_string)
            .chain((0..10).map(|i| format!("com{i}")))
            .chain((0..10).map(|i| format!("lpt{i}")))
            .collect();
        let mixed = |s: &str| -> String {
            s.chars()
                .enumerate()
                .map(|(i, c)| {
                    if i % 2 == 0 {
                        c.to_ascii_uppercase()
                    } else {
                        c
                    }
                })
                .collect()
        };
        for name in &names {
            for case in [name.clone(), name.to_uppercase(), mixed(name)] {
                assert!(reserved(case.as_bytes()), "{case}");
                assert!(reserved(format!("{case}.txt").as_bytes()), "{case}.txt");
                assert!(reserved(format!("{case}.").as_bytes()), "{case}.");
                let at = format!("n/{case}");
                let mid = format!("n/{case}/x");
                assert_eq!(
                    FoldSet::new(false).put(mid.as_bytes()),
                    Some(PutRefusal::Reserved {
                        seg: case.clone().into_bytes()
                    }),
                    "{mid}"
                );
                assert_eq!(
                    FoldSet::new(false).put(at.as_bytes()),
                    Some(PutRefusal::Reserved {
                        seg: case.clone().into_bytes()
                    }),
                    "{at}"
                );
            }
        }
        for ok in [
            "console",
            "x.con",
            "com10",
            "lpt",
            "nul2",
            "auxiliary",
            "con_",
            "0con",
            "comx",
            "con-1",
            "prn9",
            "lpt10",
            "com",
        ] {
            assert!(!reserved(ok.as_bytes()), "{ok}");
            assert_eq!(FoldSet::new(false).put(format!("n/{ok}").as_bytes()), None);
        }
        for dot in ["note.", "v1.2.", "a..", "AUX.log", "trail./x"] {
            assert!(reserved(dot.split('/').next().unwrap().as_bytes()), "{dot}");
        }
    }

    #[test]
    fn the_malformed_key_table_and_the_caps() {
        // the store contract's malformed table: a leading empty segment, a dot walk, a blank,
        // a tab, a trailing slash, a backslash, a leading dot, underscore or dash, a colon, a
        // plus, a double slash, and a segment past 200 bytes
        for bad in [
            "/workspace/x",
            "workspace/../x",
            "workspace/./x",
            "workspace/a b",
            "workspace/a\tb",
            "workspace/x/",
            "workspace/x\\y",
            "workspace/.x",
            "workspace/_x",
            "workspace/-x",
            "workspace/x:y",
            "workspace/x+y",
            "workspace//x",
        ] {
            assert!(!key_ok(bad.as_bytes(), b".md", false), "{bad}");
        }
        let long = format!("workspace/{}", "a".repeat(201));
        assert!(!key_ok(long.as_bytes(), b".md", false), "{long}");
        // the resolver gate's table: a blank, a newline, a leading dot, a leading underscore, a
        // non-ASCII segment, a segment ending in the suffix before the last, and a 513 byte key
        for bad in ["bad key", "a\nb", ".x", "a/_b", "c/\u{03a3}"] {
            assert!(!key_ok(bad.as_bytes(), b"", false), "{bad}");
        }
        assert!(!key_ok(b"u/a.md/x", b".md", true));
        let k513 = format!(
            "{}/{}/{}",
            "a".repeat(200),
            "b".repeat(200),
            "c".repeat(111)
        );
        assert_eq!(k513.len(), 513);
        assert!(!key_ok(k513.as_bytes(), b".md", true));
        // the caps and the allowed bytes hold
        let seg200 = "a".repeat(200);
        let seg201 = "a".repeat(201);
        assert!(seg_ok(seg200.as_bytes()) && !seg_ok(seg201.as_bytes()));
        assert!(key_ok(
            format!("{seg200}/{seg200}").as_bytes(),
            b".md",
            true
        ));
        assert!(key_ok(b"A.Z_a-z.09/0-1_2.3", b"", false));
        let k512 = format!(
            "{}/{}/{}",
            "a".repeat(200),
            "b".repeat(200),
            "d".repeat(110)
        );
        assert_eq!(k512.len(), 512);
        assert!(key_ok(k512.as_bytes(), b".md", true));
        // the prefix forms
        assert!(!list_prefix_ok(b"a/.b", b"", false));
        assert!(!list_prefix_ok(b"u/a.md/", b".md", true));
        assert!(!whole_prefix_ok(b"a/b", b"", false));
        assert!(!whole_prefix_ok(b"a/-b/", b"", false));
    }

    #[test]
    fn the_fold_set() {
        let mut f = FoldSet::new(false);
        f.add(b"t/Alpha");
        assert_eq!(
            f.put(b"t/alpha"),
            Some(PutRefusal::Twin {
                twin: b"t/Alpha".to_vec(),
                at: b"t/alpha".to_vec(),
                whole: true
            })
        );
        assert_eq!(
            f.put(b"T/beta"),
            Some(PutRefusal::Twin {
                twin: b"t".to_vec(),
                at: b"T".to_vec(),
                whole: false
            })
        );
        assert_eq!(f.put(b"t/Alpha"), None);
        assert!(f.remove(b"t/Alpha") && !f.remove(b"t/Alpha"));
        assert_eq!(f.put(b"T/beta"), None);
        assert_eq!(
            f.put(b"x/con/y"),
            Some(PutRefusal::Reserved {
                seg: b"con".to_vec()
            })
        );
        f.add(b"x/con/z");
        f.hold(b"x/con/z");
        assert_eq!(
            f.put(b"x/con/y"),
            None,
            "a run stored as the call began stays writable"
        );
        assert_eq!(
            f.put(b"x/nul/y"),
            Some(PutRefusal::Reserved {
                seg: b"nul".to_vec()
            })
        );
        let moving = FoldSet::new(true);
        assert_eq!(
            moving.put(b"x/nul/y"),
            None,
            "the move's own call skips the reserved test"
        );
    }
}
