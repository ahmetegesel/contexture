//! store.search: the exact rule over the raw stored values, the engine the shell driver ran as
//! store-search.awk: one line of a value, ASCII case folded, a line opening with # never
//! matching, one result per entity and section with the first matching line as the snippet,
//! results in bytewise key and line order, the limit applied after the walk.

use std::collections::HashSet;

use super::walk::regular;
use super::{done, q, stdin_lines, unescape, Drv, INVALID};
use crate::keyrule::{is_multi_placeholder, is_placeholder};

/// A file's records as awk's getline reads them: split at newlines (a last line without one
/// still read), each cut at its first NUL byte; none when the file cannot be read.
fn records(path: &[u8]) -> Vec<Vec<u8>> {
    let Ok(b) = std::fs::read(crate::sys::path_of(path)) else { return Vec::new() };
    let body = b.strip_suffix(b"\n").unwrap_or(&b);
    if b.is_empty() {
        return Vec::new();
    }
    body.split(|&c| c == b'\n')
        .map(|l| match l.iter().position(|&c| c == 0) {
            Some(i) => l[..i].to_vec(),
            None => l.to_vec(),
        })
        .collect()
}

fn strip_cr(mut l: Vec<u8>) -> Vec<u8> {
    if l.last() == Some(&b'\r') {
        l.pop();
    }
    l
}

fn trim(s: &[u8]) -> &[u8] {
    let ws = |c: &u8| matches!(c, b' ' | b'\t' | b'\r' | b'\n');
    let a = s.iter().position(|c| !ws(c)).unwrap_or(s.len());
    let e = s.iter().rposition(|c| !ws(c)).map_or(a, |i| i + 1);
    &s[a..e.max(a)]
}

fn blank(c: &u8) -> bool {
    matches!(c, b' ' | b'\t')
}

fn json(s: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(s.len());
    for &c in s {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            b'\r' => o.extend_from_slice(b"\\r"),
            b'\t' => o.extend_from_slice(b"\\t"),
            b'\n' => o.extend_from_slice(b"\\n"),
            _ => o.push(c),
        }
    }
    o
}

struct Rule {
    pat: Vec<u8>,
    sec: Vec<u8>,
    ent: Vec<u8>,
    mark: Vec<u8>,
}

/// The search form and the document rules of the data file, as the engine's own reading.
fn parse_data(file: &[u8]) -> (Vec<u8>, Vec<Rule>) {
    let mut form = Vec::new();
    let mut rules = Vec::new();
    for line in records(file) {
        let line = strip_cr(line);
        let lead = line.iter().position(|c| !blank(c)).unwrap_or(line.len());
        if line[lead..].first() == Some(&b'#') || lead == line.len() {
            continue;
        }
        let (k, v) = match line.iter().position(|&c| c == b':') {
            Some(i) => {
                let rest = &line[i + 1..];
                let s = rest.iter().position(|c| !blank(c)).unwrap_or(rest.len());
                (&line[..i], &rest[s..])
            }
            None => (&line[..], &line[..]),
        };
        let (k, v) = (trim(k), trim(v));
        if k == b"search" {
            form = v.to_vec();
        } else if k == b"document" {
            let t: Vec<&[u8]> = v.split(blank).filter(|t| !t.is_empty()).collect();
            let g = |i: usize| t.get(i).map(|x| x.to_vec()).unwrap_or_default();
            rules.push(Rule { pat: g(0), sec: g(1), ent: g(2), mark: g(3) });
        }
    }
    if form.is_empty() && !rules.is_empty() {
        form = b"documents".to_vec();
    }
    (form, rules)
}

fn split_slash(s: &[u8]) -> Vec<&[u8]> {
    crate::keyrule::segments(s)
}

/// A document key pattern against a key: a <name> placeholder per segment, a final <name...>
/// admitting one or more segments, a literal segment exact.
fn pat_match(pat: &[u8], key: &[u8]) -> bool {
    let p = split_slash(pat);
    let k = split_slash(key);
    let (m, n) = (p.len(), k.len());
    if m < 1 {
        return false;
    }
    let multi = is_multi_placeholder(p[m - 1]);
    if (multi && n < m) || (!multi && n != m) {
        return false;
    }
    for i in 0..m - 1 {
        if is_placeholder(p[i]) {
            if k[i].is_empty() {
                return false;
            }
        } else if p[i] != k[i] {
            return false;
        }
    }
    if multi {
        k[m - 1..].iter().all(|s| !s.is_empty())
    } else if is_placeholder(p[m - 1]) {
        !k[m - 1].is_empty()
    } else {
        p[m - 1] == k[m - 1]
    }
}

struct Hit {
    key: Vec<u8>,
    typ: Vec<u8>,
    id: Vec<u8>,
    sec: Vec<u8>,
    snip: Vec<u8>,
}

struct Engine {
    q: Vec<u8>,
    seen: HashSet<(Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>)>,
    hits: Vec<Hit>,
}

impl Engine {
    fn match_line(&mut self, key: &[u8], sec: &[u8], typ: &[u8], id: &[u8], line: &[u8]) {
        if line.first() == Some(&b'#') {
            return;
        }
        let low = line.to_ascii_lowercase();
        if !low.windows(self.q.len()).any(|w| w == self.q.as_slice()) {
            return;
        }
        if !self.seen.insert((key.to_vec(), sec.to_vec(), typ.to_vec(), id.to_vec())) {
            return;
        }
        let mut snip: &[u8] = trim(line);
        let label = snip.iter().take_while(|c| c.is_ascii_uppercase() || **c == b'_').count();
        if label > 0 && snip.get(label) == Some(&b':') {
            snip = &snip[label + 1..];
            let sp = snip.iter().take_while(|&&c| c == b' ').count();
            snip = &snip[sp..];
        }
        let mut s = snip.to_vec();
        if s.len() >= 2 && s[0] == b'"' && s[s.len() - 1] == b'"' {
            let mut t: &[u8] = &s[1..];
            let a = t.iter().take_while(|c| blank(c)).count();
            t = &t[a..];
            let e = t.iter().rev().take_while(|c| blank(c)).count();
            t = &t[..t.len() - e];
            t = &t[..t.len().saturating_sub(1)];
            let e = t.iter().rev().take_while(|c| blank(c)).count();
            t = &t[..t.len() - e];
            s = t.to_vec();
        }
        self.hits.push(Hit { key: key.to_vec(), typ: typ.to_vec(), id: id.to_vec(), sec: sec.to_vec(), snip: s });
    }
}

/// The search's one refusal from the engine: a key whose document rules disagree on the
/// section, the engine's own line relayed inside the driver's frame as it always was.
fn sections_refusal(d: &Drv, key: &[u8]) -> ! {
    d.refuse(
        1,
        INVALID,
        &q(&[b"store.search: error: key '", key, b"' matches document rules with different sections"]),
    )
}

fn process(d: &Drv, e: &mut Engine, form: &[u8], rules: &[Rule], key: &[u8], path: &[u8]) {
    let mut matched: Vec<&Rule> = Vec::new();
    if !(form.is_empty() || form == b"flat") {
        let mut sec: &[u8] = b"";
        for r in rules {
            if !pat_match(&r.pat, key) {
                continue;
            }
            if sec.is_empty() {
                sec = &r.sec;
            } else if sec != r.sec.as_slice() {
                sections_refusal(d, key);
            }
            matched.push(r);
        }
    }
    if matched.is_empty() {
        let mut text: Vec<u8> = Vec::new();
        for l in records(path) {
            let l = strip_cr(l);
            if text.is_empty() {
                text = l;
            } else {
                text.push(b'\n');
                text.extend_from_slice(&l);
            }
        }
        if text.is_empty() {
            return;
        }
        for l in text.split(|&c| c == b'\n') {
            let l = strip_cr(l.to_vec());
            e.match_line(key, b"body", b"document", key, &l);
        }
        return;
    }
    let sec = matched[0].sec.clone();
    let def = matched.iter().find(|r| r.mark == b"-").unwrap_or(&matched[0]).ent.clone();
    // the documents: (type, id); the default document reused by every head of its type
    let mut docs: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let (mut cur, mut defdoc): (Option<usize>, Option<usize>) = (None, None);
    for line in records(path) {
        let line = strip_cr(line);
        let mut head: Option<(Vec<u8>, Vec<u8>)> = None;
        for r in &matched {
            if r.mark == b"-" {
                continue;
            }
            let ml = r.mark.len();
            if !line.starts_with(&r.mark) {
                continue;
            }
            if line.len() > ml && !blank(&line[ml]) {
                continue;
            }
            let mut t: &[u8] = &line;
            let tok = t.iter().take_while(|c| !blank(c)).count();
            let bl = t[tok..].iter().take_while(|c| blank(c)).count();
            if tok > 0 && bl > 0 {
                t = &t[tok + bl..];
            }
            if let Some(i) = t.iter().position(blank) {
                t = &t[..i];
            }
            if let Some(i) = t.iter().position(|&c| c == b'(') {
                t = &t[..i];
            }
            if t.is_empty() {
                continue;
            }
            head = Some((r.ent.clone(), t.to_vec()));
            break;
        }
        match head {
            Some((nt, nid)) => {
                if nt == def {
                    match defdoc {
                        Some(i) => cur = Some(i),
                        None => {
                            docs.push((def.clone(), key.to_vec()));
                            defdoc = Some(docs.len() - 1);
                            cur = defdoc;
                        }
                    }
                } else {
                    docs.push((nt, nid));
                    cur = Some(docs.len() - 1);
                }
            }
            None if cur.is_none() => {
                docs.push((def.clone(), key.to_vec()));
                defdoc = Some(docs.len() - 1);
                cur = defdoc;
            }
            None => {}
        }
        let (typ, id) = docs[cur.unwrap_or(0)].clone();
        e.match_line(key, &sec, &typ, &id, &line);
    }
}

pub(crate) fn search(d: &mut Drv, a: &[Vec<u8>]) -> i32 {
    d.fname = b"store.search".to_vec();
    if a.len() < 2 || a.len() > 3 {
        d.refuse(1, INVALID, b"store.search takes the namespace, the mode, and an optional limit");
    }
    let (ns, mode) = (&a[0], &a[1]);
    let lim = match a.get(2) {
        Some(l) if !l.is_empty() => l.clone(),
        _ => b"20".to_vec(),
    };
    let mode_ok = mode.first().is_some_and(u8::is_ascii_lowercase)
        && mode.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-');
    if !mode_ok {
        d.refuse(1, INVALID, &q(&[b"malformed mode '", mode, b"'"]));
    }
    if lim.is_empty() || !lim.iter().all(u8::is_ascii_digit) {
        d.refuse(1, INVALID, &q(&[b"--limit takes a number, 0 for every result: '", &lim, b"'"]));
    }
    d.store_data(b"store.search", ns);
    if mode != b"exact" {
        d.refuse(1, "ERR_CAPABILITY_UNSUPPORTED", &q(&[b"mode '", mode, b"' is not registered; registered modes: exact"]));
    }
    let mut raw: Option<Vec<u8>> = None;
    for mut l in stdin_lines() {
        if l.last() == Some(&b'\r') {
            l.pop();
        }
        if let Some(v) = l.strip_prefix(b"query=") {
            if raw.is_some() {
                d.refuse(1, INVALID, b"duplicate payload line 'query='");
            }
            raw = Some(v.to_vec());
        } else if !l.is_empty() {
            d.refuse(1, INVALID, &q(&[b"unknown payload line '", &l, b"' (query= only)"]));
        }
    }
    let Some(raw) = raw else { d.refuse(1, INVALID, b"missing the query payload") };
    let query = unescape(&raw);
    if query.iter().all(|c| matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')) {
        d.refuse(1, INVALID, b"the search query is empty");
    }
    d.cache_listings();
    let mut man: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for k in d.list_keys(b"", false, true) {
        let Some(p) = d.read_path(&k) else { continue };
        if regular(&p) {
            man.push((k, p));
        }
    }
    let (form, rules) = parse_data(&d.sd.file);
    let mut e = Engine { q: query.to_ascii_lowercase(), seen: HashSet::new(), hits: Vec::new() };
    for (k, p) in &man {
        process(d, &mut e, &form, &rules, k, p);
    }
    let limit: f64 = std::str::from_utf8(&lim).ok().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let total = e.hits.len();
    let cap = if limit > 0.0 && (total as f64) > limit { limit as usize } else { total };
    let mut o = q(&[
        b"{\"namespace\":\"",
        &json(ns),
        b"\",\"query\":\"",
        &json(&query),
        b"\",\"mode\":\"exact\",\"total_matches\":",
        total.to_string().as_bytes(),
        b",\"results\":[",
    ]);
    for (i, h) in e.hits.iter().take(cap).enumerate() {
        if i > 0 {
            o.push(b',');
        }
        o.extend_from_slice(&q(&[
            b"{\"key\":\"",
            &json(&h.key),
            b"\",\"entity_type\":\"",
            &json(&h.typ),
            b"\",\"entity_id\":\"",
            &json(&h.id),
            b"\",\"section\":\"",
            &json(&h.sec),
            b"\",\"snippet\":\"",
            &json(&h.snip),
            b"\",\"score\":0}",
        ]));
    }
    o.extend_from_slice(b"]}\n");
    d.answer(&o);
    d.notice();
    done()
}

#[cfg(test)]
mod tests {
    use super::{pat_match, Engine};
    use std::collections::HashSet;

    fn snippet(line: &[u8]) -> Option<Vec<u8>> {
        let mut e = Engine { q: b"needle".to_vec(), seen: HashSet::new(), hits: Vec::new() };
        e.match_line(b"k", b"body", b"document", b"k", line);
        e.hits.pop().map(|h| h.snip)
    }

    #[test]
    fn the_exact_line_rule() {
        assert_eq!(snippet(b"a NEEDLE here"), Some(b"a NEEDLE here".to_vec()));
        assert_eq!(snippet(b"# needle"), None);
        assert_eq!(snippet(b"  # needle"), Some(b"# needle".to_vec()));
        assert_eq!(snippet(b"  WHAT: \"  a needle  \"  "), Some(b"a needle".to_vec()));
        assert_eq!(snippet(b"OBJECTIVE:needle"), Some(b"needle".to_vec()));
        assert_eq!(snippet(b"nothing"), None);
    }

    #[test]
    fn document_patterns() {
        assert!(pat_match(b"<unit>/state", b"u1/state"));
        assert!(!pat_match(b"<unit>/state", b"u1/backlog"));
        assert!(pat_match(b"<unit>/lanes/<lane>/<rest...>", b"u1/lanes/l1/a/b"));
        assert!(!pat_match(b"<unit>/lanes/<lane>/<rest...>", b"u1/lanes/l1"));
        assert!(!pat_match(b"", b"a"));
    }
}
