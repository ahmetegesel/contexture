//! The exact search engine and its document rules: one line of a value, ASCII case folded, a
//! line opening with # never matching, one result per entity and section with the first matching
//! line as the snippet, results in bytewise key and line order, the limit applied after the walk.

use std::collections::HashSet;

use crate::text::{trim_line, unescape};

use super::declaration::Declaration;
use super::key::pattern_admits;

/// One document rule of a declaration: the key pattern, its section, its entity type, and the
/// head marker (or -).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DocumentRule {
    pub pattern: Vec<u8>,
    pub section: Vec<u8>,
    pub entity: Vec<u8>,
    pub marker: Vec<u8>,
}

/// The search form and the document rules a declaration carries.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SearchSchema {
    pub form: Vec<u8>,
    pub rules: Vec<DocumentRule>,
}

impl SearchSchema {
    /// The search schema of a validated declaration.
    pub fn from_declaration(d: &Declaration) -> SearchSchema {
        let mut rules = Vec::with_capacity(d.documents.len());
        for line in &d.documents {
            let parts: Vec<&[u8]> = line.split(|&c| c == b'\t').collect();
            let part = |i: usize| parts.get(i).map_or_else(Vec::new, |p| p.to_vec());
            rules.push(DocumentRule {
                pattern: part(0),
                section: part(1),
                entity: part(2),
                marker: part(3),
            });
        }
        SearchSchema {
            form: d.form.clone(),
            rules,
        }
    }
}

/// One search hit in the answer: the key, the entity's type and id, the section, the snippet,
/// and the score, always 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub key: Vec<u8>,
    pub entity_type: Vec<u8>,
    pub entity_id: Vec<u8>,
    pub section: Vec<u8>,
    pub snippet: Vec<u8>,
    pub score: u8,
}

/// The result of one exact search: the total count of every hit the walk found and the ordered
/// hits the limit lets through.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    pub total_matches: usize,
    pub hits: Vec<SearchHit>,
}

/// A search refusal as a kind with its values; the storage layer renders today's sentences.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchRefusal {
    Args,
    MalformedMode { mode: Vec<u8> },
    MalformedLimit { limit: Vec<u8> },
    ModeNotRegistered { mode: Vec<u8> },
    DuplicateQuery,
    UnknownPayloadLine { line: Vec<u8> },
    MissingQuery,
    EmptyQuery,
    SectionClash { key: Vec<u8> },
}

/// The exact rule's score: every hit scores 0.
pub const EXACT_SCORE: u8 = 0;

/// Fold a query for the exact rule: ASCII letters lowered, every other byte as it stands.
pub fn fold_query(query: &[u8]) -> Vec<u8> {
    query.to_ascii_lowercase()
}

fn find_folded(hay: &[u8], folded: &[u8]) -> Option<usize> {
    if folded.is_empty() || hay.len() < folded.len() {
        return None;
    }
    hay.windows(folded.len()).position(|w| {
        w.iter()
            .map(|c| c.to_ascii_lowercase())
            .eq(folded.iter().copied())
    })
}

/// Whether one line of a value matches a folded query: a line opening with `#` never matches.
pub fn line_matches(line: &[u8], folded_query: &[u8]) -> bool {
    if line.first() == Some(&b'#') {
        return false;
    }
    find_folded(line, folded_query).is_some()
}

/// The snippet of a matching line: the line trimmed of blanks, then a leading `[A-Z_]+` label
/// and its colon with the blanks after it, then one outer quote pair and the blanks beside it.
pub fn exact_snippet(line: &[u8]) -> Vec<u8> {
    let mut sn = trim_line(line);
    let label = sn
        .iter()
        .take_while(|c| c.is_ascii_uppercase() || **c == b'_')
        .count();
    if label > 0 && sn.get(label) == Some(&b':') {
        sn = &sn[label + 1..];
        let sp = sn.iter().take_while(|&&c| c == b' ').count();
        sn = &sn[sp..];
    }
    let mut s = sn.to_vec();
    if s.len() >= 2 && s[0] == b'"' && s[s.len() - 1] == b'"' {
        let mut t: &[u8] = &s[1..];
        let a = t.iter().take_while(|c| blank(c)).count();
        t = &t[a..];
        let e = t.iter().rev().take_while(|c| blank(c)).count();
        t = &t[..t.len().saturating_sub(e)];
        t = &t[..t.len().saturating_sub(1)];
        let e = t.iter().rev().take_while(|c| blank(c)).count();
        t = &t[..t.len().saturating_sub(e)];
        s = t.to_vec();
    }
    s
}

/// The one exact line-match rule: an ASCII case-folded substring of one line, a column-0 `#`
/// line never matching, the snippet trimmed of its label and outer quote pair, score 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExactMatcher {
    folded: Vec<u8>,
}

impl ExactMatcher {
    pub fn new(query: &[u8]) -> ExactMatcher {
        ExactMatcher {
            folded: fold_query(query),
        }
    }

    /// The folded query the matcher compares against.
    pub fn folded(&self) -> &[u8] {
        &self.folded
    }

    /// Whether this line matches the query.
    pub fn matches(&self, line: &[u8]) -> bool {
        line_matches(line, &self.folded)
    }

    /// The snippet a matching line shows.
    pub fn snippet(&self, line: &[u8]) -> Vec<u8> {
        exact_snippet(line)
    }
}

fn strip_cr(mut l: Vec<u8>) -> Vec<u8> {
    if l.last() == Some(&b'\r') {
        l.pop();
    }
    l
}

fn blank(c: &u8) -> bool {
    matches!(c, b' ' | b'\t')
}

fn json_bytes(s: &[u8]) -> Vec<u8> {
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

/// A value's records as the engine reads them: split at newlines (a last line without one
/// still read), each cut at its first NUL byte.
fn value_records(content: &[u8]) -> Vec<Vec<u8>> {
    if content.is_empty() {
        return Vec::new();
    }
    let body = content.strip_suffix(b"\n").unwrap_or(content);
    body.split(|&c| c == b'\n')
        .map(|l| match l.iter().position(|&c| c == 0) {
            Some(i) => l[..i].to_vec(),
            None => l.to_vec(),
        })
        .collect()
}

/// An entity and section already counted by the walk: key, section, entity type, entity id.
pub type Seen = (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>);

/// One hit of the walk before it becomes a search answer's hit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineHit {
    pub key: Vec<u8>,
    pub typ: Vec<u8>,
    pub id: Vec<u8>,
    pub sec: Vec<u8>,
    pub snip: Vec<u8>,
}

/// The engine's walk state: the lowercase query, the entities and sections already counted,
/// and the hits in the walk's order.
pub struct Engine {
    pub q: Vec<u8>,
    pub seen: HashSet<Seen>,
    pub hits: Vec<EngineHit>,
}

impl Engine {
    pub fn new(query: &[u8]) -> Engine {
        Engine {
            q: fold_query(query),
            seen: HashSet::new(),
            hits: Vec::new(),
        }
    }

    /// One line of a value against the query, counted once per key, section, type, and id.
    pub fn match_line(&mut self, key: &[u8], sec: &[u8], typ: &[u8], id: &[u8], line: &[u8]) {
        if !line_matches(line, &self.q) {
            return;
        }
        if !self
            .seen
            .insert((key.to_vec(), sec.to_vec(), typ.to_vec(), id.to_vec()))
        {
            return;
        }
        self.hits.push(EngineHit {
            key: key.to_vec(),
            typ: typ.to_vec(),
            id: id.to_vec(),
            sec: sec.to_vec(),
            snip: exact_snippet(line),
        });
    }
}

fn process(
    e: &mut Engine,
    form: &[u8],
    rules: &[DocumentRule],
    key: &[u8],
    content: &[u8],
) -> Result<(), SearchRefusal> {
    let mut matched: Vec<&DocumentRule> = Vec::new();
    if !(form.is_empty() || form == b"flat") {
        let mut sec: &[u8] = b"";
        for r in rules {
            if !pattern_admits(&r.pattern, key) {
                continue;
            }
            if sec.is_empty() {
                sec = &r.section;
            } else if sec != r.section.as_slice() {
                return Err(SearchRefusal::SectionClash { key: key.to_vec() });
            }
            matched.push(r);
        }
    }
    if matched.is_empty() {
        let mut text: Vec<u8> = Vec::new();
        for l in value_records(content) {
            let l = strip_cr(l);
            if text.is_empty() {
                text = l;
            } else {
                text.push(b'\n');
                text.extend_from_slice(&l);
            }
        }
        if text.is_empty() {
            return Ok(());
        }
        for l in text.split(|&c| c == b'\n') {
            let l = strip_cr(l.to_vec());
            e.match_line(key, b"body", b"document", key, &l);
        }
        return Ok(());
    }
    let sec = matched[0].section.clone();
    let def = matched
        .iter()
        .find(|r| r.marker == b"-")
        .unwrap_or(&matched[0])
        .entity
        .clone();
    let mut entries: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let (mut cur, mut defdoc): (Option<usize>, Option<usize>) = (None, None);
    for line in value_records(content) {
        let line = strip_cr(line);
        let mut head: Option<(Vec<u8>, Vec<u8>)> = None;
        for r in &matched {
            if r.marker == b"-" {
                continue;
            }
            let ml = r.marker.len();
            if !line.starts_with(&r.marker) {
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
            head = Some((r.entity.clone(), t.to_vec()));
            break;
        }
        match head {
            Some((nt, nid)) => {
                if nt == def {
                    match defdoc {
                        Some(i) => cur = Some(i),
                        None => {
                            entries.push((def.clone(), key.to_vec()));
                            defdoc = Some(entries.len() - 1);
                            cur = defdoc;
                        }
                    }
                } else {
                    entries.push((nt, nid));
                    cur = Some(entries.len() - 1);
                }
            }
            None if cur.is_none() => {
                entries.push((def.clone(), key.to_vec()));
                defdoc = Some(entries.len() - 1);
                cur = defdoc;
            }
            None => {}
        }
        let (typ, id) = entries.get(cur.unwrap_or(0)).cloned().unwrap_or_default();
        e.match_line(key, &sec, &typ, &id, &line);
    }
    Ok(())
}

/// The exact search over the scan values: the schema's form and rules, the raw stored values,
/// the query, and the limit (0 means every result). Values are walked in bytewise key order;
/// the limit applies after the whole walk and the total counts every hit.
///
/// # Errors
///
/// Returns `SectionClash` when one key's document rules disagree on the section.
pub fn exact_search(
    schema: &SearchSchema,
    values: &[(Vec<u8>, Vec<u8>)],
    query: &[u8],
    limit: u64,
) -> Result<SearchResult, SearchRefusal> {
    let mut ordered: Vec<&(Vec<u8>, Vec<u8>)> = values.iter().collect();
    ordered.sort_by(|a, b| a.0.cmp(&b.0));
    let mut e = Engine::new(query);
    for (key, content) in ordered {
        process(&mut e, &schema.form, &schema.rules, key, content)?;
    }
    let total = e.hits.len();
    let cap = if limit == 0 {
        total
    } else {
        usize::try_from(limit).map_or(total, |l| total.min(l))
    };
    let hits = e
        .hits
        .into_iter()
        .take(cap)
        .map(|h| SearchHit {
            key: h.key,
            entity_type: h.typ,
            entity_id: h.id,
            section: h.sec,
            snippet: h.snip,
            score: EXACT_SCORE,
        })
        .collect();
    Ok(SearchResult {
        total_matches: total,
        hits,
    })
}

/// The one compact JSON line the exact search answers: the namespace, the query, the exact
/// mode, the total matches, and the limited hits with score 0.
pub fn search_answer(namespace: &[u8], query: &[u8], result: &SearchResult) -> Vec<u8> {
    let mut o = Vec::new();
    o.extend_from_slice(b"{\"namespace\":\"");
    o.extend_from_slice(&json_bytes(namespace));
    o.extend_from_slice(b"\",\"query\":\"");
    o.extend_from_slice(&json_bytes(query));
    o.extend_from_slice(b"\",\"mode\":\"exact\",\"total_matches\":");
    o.extend_from_slice(result.total_matches.to_string().as_bytes());
    o.extend_from_slice(b",\"results\":[");
    for (i, h) in result.hits.iter().enumerate() {
        if i > 0 {
            o.push(b',');
        }
        o.extend_from_slice(b"{\"key\":\"");
        o.extend_from_slice(&json_bytes(&h.key));
        o.extend_from_slice(b"\",\"entity_type\":\"");
        o.extend_from_slice(&json_bytes(&h.entity_type));
        o.extend_from_slice(b"\",\"entity_id\":\"");
        o.extend_from_slice(&json_bytes(&h.entity_id));
        o.extend_from_slice(b"\",\"section\":\"");
        o.extend_from_slice(&json_bytes(&h.section));
        o.extend_from_slice(b"\",\"snippet\":\"");
        o.extend_from_slice(&json_bytes(&h.snippet));
        o.extend_from_slice(b"\",\"score\":");
        o.extend_from_slice(h.score.to_string().as_bytes());
        o.push(b'}');
    }
    o.extend_from_slice(b"]}\n");
    o
}

/// The mode token rule: lowercase opening, then lowercase letters, digits, underscore, dash.
///
/// # Errors
///
/// Returns `MalformedMode` carrying the mode when it breaks the token rule.
pub fn check_search_mode(mode: &[u8]) -> Result<(), SearchRefusal> {
    let ok = mode.first().is_some_and(u8::is_ascii_lowercase)
        && mode
            .iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-');
    if ok {
        Ok(())
    } else {
        Err(SearchRefusal::MalformedMode {
            mode: mode.to_vec(),
        })
    }
}

/// The optional limit argument: empty or absent means 20, digits alone, parsed with a value too
/// large for a machine number meaning every result.
///
/// # Errors
///
/// Returns `MalformedLimit` carrying the limit value when it is not a number.
pub fn check_search_limit(arg: Option<&[u8]>) -> Result<u64, SearchRefusal> {
    let raw: &[u8] = match arg {
        Some(l) if !l.is_empty() => l,
        _ => b"20",
    };
    if raw.is_empty() || !raw.iter().all(u8::is_ascii_digit) {
        return Err(SearchRefusal::MalformedLimit {
            limit: raw.to_vec(),
        });
    }
    let value = std::str::from_utf8(raw)
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(u64::MAX);
    Ok(value)
}

/// Whether a mode is in the registered list.
///
/// # Errors
///
/// Returns `ModeNotRegistered` carrying the mode when the registry does not hold it.
pub fn check_registered_mode(mode: &[u8], registered: &[&[u8]]) -> Result<(), SearchRefusal> {
    if registered.contains(&mode) {
        Ok(())
    } else {
        Err(SearchRefusal::ModeNotRegistered {
            mode: mode.to_vec(),
        })
    }
}

/// The query payload of the search wire: the lines after NUL bytes are dropped and trailing
/// empty lines removed; one query= line, its value unescaped, not blank. A trailing CR on a
/// line is dropped.
///
/// # Errors
///
/// Returns the payload error's kind with its values.
pub fn query_from_lines(lines: &[Vec<u8>]) -> Result<Vec<u8>, SearchRefusal> {
    let mut raw: Option<Vec<u8>> = None;
    for line in lines {
        let mut l = line.clone();
        if l.last() == Some(&b'\r') {
            l.pop();
        }
        if let Some(v) = l.strip_prefix(b"query=") {
            if raw.is_some() {
                return Err(SearchRefusal::DuplicateQuery);
            }
            raw = Some(v.to_vec());
        } else if !l.is_empty() {
            return Err(SearchRefusal::UnknownPayloadLine { line: l });
        }
    }
    let Some(raw) = raw else {
        return Err(SearchRefusal::MissingQuery);
    };
    let query = unescape(&raw);
    if query
        .iter()
        .all(|c| matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r'))
    {
        return Err(SearchRefusal::EmptyQuery);
    }
    Ok(query)
}
