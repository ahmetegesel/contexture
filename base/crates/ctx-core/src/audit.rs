//! The audit: every check the unit audit reports, over the parsed model.

use crate::model::is_date_slug;
use crate::model::Kind;
use crate::text::{jbool, jstr, jstr_opt, q_join};

/// af: one audit finding.
struct Af {
    code: &'static [u8],
    severity: &'static [u8],
    slug: Option<Vec<u8>>,
    line: Option<usize>,
    detail: Option<Vec<u8>>,
    first_line: Option<usize>,
    occurrence: Option<usize>,
}

/// One audit's answer: the record's data protocol bytes and whether the record was clean (no
/// error finding), the app's exit code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub wire: Vec<u8>,
    pub clean: bool,
}

pub fn audit(u: &[u8], kb: &crate::model::Art, kj: &crate::model::Art) -> Verdict {
    let mut afs: Vec<Af> = Vec::new();
    let mut dirty = false;
    // group 1: the raw journal lines
    let mut seen: std::collections::HashMap<Vec<u8>, (usize, usize)> =
        std::collections::HashMap::new();
    let mut owner: Option<Vec<u8>> = None;
    for (i, l) in kj.lines.iter().enumerate() {
        let head = l.body.as_slice();
        let line = i + 1;
        if let Some(rest) = head.strip_prefix(b"@entry ") {
            let mut ws = rest.trim_ascii_start().split(|&c| c == b' ' || c == b'\t');
            let s = ws.next().unwrap_or_default().to_vec();
            owner = Some(s.clone());
            let e = seen.entry(s.clone()).or_insert((line, 0));
            e.1 += 1;
            if e.0 != line {
                afs.push(Af {
                    code: b"LEGACY_DUPLICATE_SLUG",
                    severity: b"warning",
                    slug: Some(s.clone()),
                    line: Some(line),
                    detail: None,
                    first_line: Some(e.0),
                    occurrence: Some(e.1),
                });
            }
            if !is_date_slug(&s) {
                afs.push(Af {
                    code: b"DATELESS_SLUG",
                    severity: b"error",
                    slug: Some(s.clone()),
                    line: Some(line),
                    detail: None,
                    first_line: None,
                    occurrence: None,
                });
                dirty = true;
            }
            if inline_marker(head) {
                afs.push(Af {
                    code: b"INLINE_MARKER",
                    severity: b"error",
                    slug: Some(s),
                    line: Some(line),
                    detail: None,
                    first_line: None,
                    occurrence: None,
                });
                dirty = true;
            }
            continue;
        }
        if head.starts_with(b"  [") && bracketed_field(head) {
            afs.push(Af {
                code: b"BRACKETED_FIELD",
                severity: b"error",
                slug: owner.clone(),
                line: Some(line),
                detail: Some(head[2..].to_vec()),
                first_line: None,
                occurrence: None,
            });
            dirty = true;
        }
        let mut ws = head.split(|&c| c == b' ' || c == b'\t');
        let w = ws.find(|x| !x.is_empty()).unwrap_or_default();
        if w == b"CLOSES:" || w == b"SUPERSEDES:" {
            let mut val = head;
            if let Some(p) = find_marker(val) {
                val = &val[p..];
            }
            let mut end = val.len();
            if let Some(p) = val.windows(3).position(|w| w == b" - ") {
                end = end.min(p);
            }
            if let Some(p) = val.windows(2).position(|w| w == b" (") {
                end = end.min(p);
            }
            let val = &val[..end];
            if !val.split(|&c| c == b' ' || c == b'\t').any(is_date_slug) {
                afs.push(Af {
                    code: b"SLUGLESS_CLOSER",
                    severity: b"error",
                    slug: owner.clone(),
                    line: Some(line),
                    detail: None,
                    first_line: None,
                    occurrence: None,
                });
                dirty = true;
            }
        }
    }
    // group 2
    let mut prior: std::collections::HashSet<Vec<u8>> = std::collections::HashSet::new();
    let mut seen2: std::collections::HashSet<Vec<u8>> = std::collections::HashSet::new();
    for it in &kj.items {
        if it.kind() != Kind::Entry {
            continue;
        }
        for c in &it.closers {
            for t in &c.targets {
                if !prior.contains(t) && !seen2.contains(t) {
                    seen2.insert(t.clone());
                    afs.push(Af {
                        code: b"DANGLING_CLOSER",
                        severity: b"error",
                        slug: Some(it.slug().to_vec()),
                        line: Some(c.line),
                        detail: Some(t.clone()),
                        first_line: None,
                        occurrence: None,
                    });
                    dirty = true;
                }
            }
        }
        prior.insert(it.slug().to_vec());
    }
    for it in &kj.items {
        if it.kind() == Kind::Entry && it.know && it.closed_by == 0 {
            afs.push(Af {
                code: b"UNHARVESTED_KNOWLEDGE",
                severity: b"error",
                slug: Some(it.slug().to_vec()),
                line: Some(it.head_line),
                detail: None,
                first_line: None,
                occurrence: None,
            });
            dirty = true;
        }
    }
    let mut donewhats: Vec<Vec<u8>> = Vec::new();
    for it in &kj.items {
        if it.kind() != Kind::Entry {
            continue;
        }
        if let Some(w) = &it.what {
            donewhats.push(w.clone());
        }
        for (k, v) in &it.extra_fields {
            if k == b"WHAT" {
                donewhats.push(v.clone());
            }
        }
    }
    for it in &kb.items {
        if it.kind() != Kind::Task || it.status() != b"DONE" {
            continue;
        }
        let needle = q_join(&[b"backlog/", it.slug(), b": DONE"]);
        if !donewhats.iter().any(|w| contains(w, &needle)) {
            afs.push(Af {
                code: b"DONE_WITHOUT_EVENT",
                severity: b"error",
                slug: Some(it.slug().to_vec()),
                line: None,
                detail: None,
                first_line: None,
                occurrence: None,
            });
            dirty = true;
        }
    }
    for it in &kj.items {
        if it.kind() != Kind::Entry {
            continue;
        }
        let s = it.slug();
        if is_date_slug(s) && s[..10].to_vec().as_slice() >= b"2026-09-18" && it.thread.is_none() {
            afs.push(Af {
                code: b"MISSING_THREAD",
                severity: b"error",
                slug: Some(s.to_vec()),
                line: Some(it.head_line),
                detail: None,
                first_line: None,
                occurrence: None,
            });
            dirty = true;
        }
    }
    let mut o = q_join(&[
        b"{\"unit\":",
        &jstr(u),
        b",\"clean\":",
        jbool(!dirty),
        b",\"findings\":[",
    ]);
    for (i, a) in afs.iter().enumerate() {
        if i > 0 {
            o.push(b',');
        }
        o.extend_from_slice(&q_join(&[
            b"{\"code\":",
            &jstr(a.code),
            b",\"severity\":",
            &jstr(a.severity),
            b",\"slug\":",
            &jstr_opt(a.slug.as_deref()),
            b",\"line\":",
            a.line
                .map(|n| n.to_string())
                .unwrap_or_else(|| "null".into())
                .as_bytes(),
            b",\"detail\":",
            &jstr_opt(a.detail.as_deref()),
            b",\"first_line\":",
            a.first_line
                .map(|n| n.to_string())
                .unwrap_or_else(|| "null".into())
                .as_bytes(),
            b",\"occurrence\":",
            a.occurrence
                .map(|n| n.to_string())
                .unwrap_or_else(|| "null".into())
                .as_bytes(),
            b"}",
        ]));
    }
    o.extend_from_slice(b"],\"open_threads\":[");
    let mut first = true;
    for it in &kj.items {
        if it.kind() != Kind::Entry || it.closed_by != 0 {
            continue;
        }
        let Some(t) = it.thread.as_deref().filter(|t| *t != b"none") else {
            continue;
        };
        if !first {
            o.push(b',');
        }
        first = false;
        o.extend_from_slice(&q_join(&[
            b"{\"slug\":",
            &jstr(it.slug()),
            b",\"thread\":",
            &jstr(t),
            b",\"line\":",
            it.tline.to_string().as_bytes(),
            b"}",
        ]));
    }
    o.extend_from_slice(b"]}");
    Verdict {
        wire: o,
        clean: !dirty,
    }
}

fn inline_marker(head: &[u8]) -> bool {
    [&b"[THREAD:"[..], b"[KNOWLEDGE:", b"[RHYTHM:"]
        .iter()
        .any(|m| head.windows(m.len()).any(|w| w == *m))
}

fn bracketed_field(head: &[u8]) -> bool {
    for k in [
        &b"THREAD"[..],
        b"KNOWLEDGE",
        b"GROUP",
        b"RHYTHM",
        b"REF",
        b"CLOSES",
        b"SUPERSEDES",
    ] {
        if head.starts_with(b"  [")
            && head[3..].starts_with(k)
            && head.get(3 + k.len()) == Some(&b':')
        {
            return true;
        }
    }
    false
}

fn find_marker(v: &[u8]) -> Option<usize> {
    for marker in [&b"CLOSES:"[..], b"SUPERSEDES:"] {
        if let Some(p) = v.windows(marker.len()).position(|w| w == marker) {
            let mut q = p + marker.len();
            while q < v.len() && (v[q] == b' ' || v[q] == b'\t') {
                q += 1;
            }
            return Some(q);
        }
    }
    None
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    hay.windows(needle.len()).any(|w| w == needle)
}
