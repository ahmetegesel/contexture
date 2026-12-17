//! The record model: every artifact's stored value read into typed items that hold all of their
//! content (the schema fields, the extra fields, the head text, the extra lines), each item
//! rendered canonical through one renderer, the positional fields (occurrence, sequence, the
//! closure, supersession) derived, and the JSON answers of the schemas built from the same
//! fields. This is the unit module's lib/model.awk and lib/canon.awk in Rust.

use std::collections::HashMap;

use crate::text::{is_blank, jbool, jstr, jstr_opt, lines_of, nb, text_of, trimb, Line};

/// One closer line of an entry: its kind, targets, verdict, reason, and the extra text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Closer {
    pub kind: Vec<u8>,
    pub targets: Vec<Vec<u8>>,
    pub verdict: Option<Vec<u8>>,
    pub reason: Option<Vec<u8>>,
    pub xt: Option<Vec<u8>>,
    pub line: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Task,
    Finding,
    Entry,
    Anchor,
    Opaque,
}

/// One parsed item of a block artifact.
#[derive(Clone, Debug, Default)]
pub struct Item {
    pub kind: Option<Kind>,
    pub head: Vec<u8>,
    pub head_line: usize,
    pub end_line: usize,
    pub head_text: Option<Vec<u8>>,
    pub extra_fields: Vec<(Vec<u8>, Vec<u8>)>,
    pub extra_lines: Vec<Vec<u8>>,
    pub status: Option<Vec<u8>>,
    pub objective: Option<Vec<u8>>,
    pub refs: Vec<Vec<u8>>,
    pub desc: Option<Vec<u8>>,
    pub crit: Option<Vec<u8>>,
    pub det: Option<Vec<u8>>,
    pub name: Option<Vec<u8>>,
    pub sup_name: Option<Vec<u8>>,
    pub sup_reason: Option<Vec<u8>>,
    pub summary: Option<Vec<u8>>,
    pub slug: Option<Vec<u8>>,
    pub anchor: Option<Vec<u8>>,
    pub what: Option<Vec<u8>>,
    pub group: Option<Vec<u8>>,
    pub rhythm: Option<Vec<u8>>,
    pub thread: Option<Vec<u8>>,
    pub know: bool,
    pub legacy_status: Option<Vec<u8>>,
    pub closers: Vec<Closer>,
    pub tline: usize,
    pub adate: Option<Vec<u8>>,
    pub cont: Option<Vec<u8>>,
    pub att: Option<Vec<u8>>,
    pub occurrence: usize,
    pub closed_by: usize,
    pub closed_by_closer: usize,
}

impl Item {
    pub fn kind(&self) -> Kind {
        self.kind.unwrap_or(Kind::Opaque)
    }
    pub fn slug(&self) -> &[u8] {
        self.slug.as_deref().unwrap_or_default()
    }
    pub fn name(&self) -> &[u8] {
        self.name.as_deref().unwrap_or_default()
    }
    pub fn status(&self) -> &[u8] {
        self.status.as_deref().unwrap_or(b"TODO")
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BlockKind {
    Backlog,
    Knowledge,
    Journal,
    LaneJournal,
}

/// A lookup's miss: the model reports absence, the caller names the refusal it prints.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Absent;

/// One artifact's value and, for a block artifact, its parsed items.
#[derive(Clone, Debug)]
pub struct Art {
    pub present: bool,
    pub lines: Vec<Line>,
    pub eofnl: bool,
    pub block: Option<BlockKind>,
    pub preamble: Option<Vec<u8>>,
    pub items: Vec<Item>,
    pub superseded_by: HashMap<Vec<u8>, Vec<u8>>,
}

impl Art {
    pub fn absent() -> Art {
        Art {
            present: false,
            lines: Vec::new(),
            eofnl: true,
            block: None,
            preamble: None,
            items: Vec::new(),
            superseded_by: HashMap::new(),
        }
    }
    pub fn value(present: bool, bytes: &[u8], block: Option<BlockKind>) -> Art {
        if !present {
            return Art::absent();
        }
        let (lines, eofnl) = lines_of(bytes);
        let mut a = Art {
            present,
            lines,
            eofnl,
            block,
            preamble: None,
            items: Vec::new(),
            superseded_by: HashMap::new(),
        };
        if let Some(kind) = block {
            a.parse_art(kind);
        } else {
            a.preamble = Some(bytes.to_vec());
        }
        a
    }
    pub fn bytes(&self) -> Vec<u8> {
        crate::text::value_of(&self.lines, self.eofnl)
    }
    pub fn line(&self, n: usize) -> &[u8] {
        self.lines
            .get(n.saturating_sub(1))
            .map(|l| l.body.as_slice())
            .unwrap_or_default()
    }

    fn parse_art(&mut self, kind: BlockKind) {
        let mut heads: Vec<usize> = Vec::new();
        for (i, l) in self.lines.iter().enumerate() {
            let t = l.body.as_slice();
            let head = match kind {
                BlockKind::Journal | BlockKind::LaneJournal => {
                    t.starts_with(b"@entry ") || t.starts_with(b"@anchor ")
                }
                _ => t.first() == Some(&b'@') && t.get(1).is_some_and(u8::is_ascii_alphabetic),
            };
            if head {
                heads.push(i + 1);
            }
        }
        self.preamble = Some(match heads.first() {
            Some(&h) => text_of(&self.lines, self.eofnl, 1, h - 1),
            None => text_of(&self.lines, self.eofnl, 1, self.lines.len()),
        });
        let mut items = Vec::new();
        for (i, &h) in heads.iter().enumerate() {
            let e = if i + 1 < heads.len() {
                heads[i + 1] - 1
            } else {
                self.lines.len()
            };
            let mut it = Item {
                head_line: h,
                end_line: e,
                kind: Some(kind_of(kind, self.line(h))),
                ..Item::default()
            };
            match it.kind() {
                Kind::Task => parse_task(&self.lines, self.eofnl, &mut it),
                Kind::Finding => parse_finding(&self.lines, self.eofnl, &mut it),
                Kind::Entry => parse_entry(&self.lines, self.eofnl, &mut it),
                Kind::Anchor => parse_anchor(&self.lines, self.eofnl, &mut it),
                Kind::Opaque => parse_opaque(&self.lines, self.eofnl, &mut it),
            }
            items.push(it);
        }
        self.items = items;
        match kind {
            BlockKind::Journal | BlockKind::LaneJournal => self.derive_journal(),
            BlockKind::Knowledge => self.derive_knowledge(),
            BlockKind::Backlog => {}
        }
    }

    fn derive_journal(&mut self) {
        let mut count: HashMap<Vec<u8>, usize> = HashMap::new();
        for it in self.items.iter_mut() {
            if it.kind() != Kind::Entry {
                continue;
            }
            let s = it.slug().to_vec();
            let n = count.entry(s).or_insert(0);
            *n += 1;
            it.occurrence = *n;
        }
        let mut nc: HashMap<Vec<u8>, usize> = HashMap::new();
        let mut ncc: HashMap<Vec<u8>, usize> = HashMap::new();
        for i in (0..self.items.len()).rev() {
            if self.items[i].kind() != Kind::Entry {
                continue;
            }
            let s = self.items[i].slug().to_vec();
            self.items[i].closed_by = nc.get(&s).copied().unwrap_or(0);
            self.items[i].closed_by_closer = ncc.get(&s).copied().unwrap_or(0);
            for c in (0..self.items[i].closers.len()).rev() {
                for t in self.items[i].closers[c].targets.iter().rev() {
                    nc.insert(t.clone(), i + 1);
                    ncc.insert(t.clone(), c + 1);
                }
            }
        }
    }

    fn derive_knowledge(&mut self) {
        for it in &self.items {
            if it.kind() != Kind::Finding {
                continue;
            }
            if let Some(n) = &it.sup_name {
                self.superseded_by
                    .entry(n.clone())
                    .or_insert_with(|| it.name.clone().unwrap_or_default());
            }
        }
    }

    /// The successor a SUPERSEDES line of another finding in this knowledge names `name` by.
    pub fn successor(&self, name: &[u8]) -> Option<&[u8]> {
        self.superseded_by.get(name).map(Vec::as_slice)
    }

    /// # Errors
    ///
    /// Returns [`Absent`] when no task with this slug is present.
    pub fn find_task(&self, slug: &[u8]) -> Result<usize, Absent> {
        self.items
            .iter()
            .position(|it| it.kind() == Kind::Task && it.slug() == slug)
            .ok_or(Absent)
    }
    /// # Errors
    ///
    /// Returns [`Absent`] when no finding with this name is present.
    pub fn find_finding(&self, name: &[u8]) -> Result<usize, Absent> {
        self.items
            .iter()
            .position(|it| it.kind() == Kind::Finding && it.name() == name)
            .ok_or(Absent)
    }
    pub fn held(&self, slug: &[u8]) -> Option<usize> {
        self.items
            .iter()
            .position(|it| it.kind() == Kind::Entry && it.slug() == slug)
    }
    pub fn live_flag(&self, slug: &[u8]) -> bool {
        self.items.iter().any(|it| {
            it.kind == Some(Kind::Entry) && it.slug() == slug && it.know && it.closed_by == 0
        })
    }
    pub fn last_occurrence(&self, slug: &[u8]) -> Option<usize> {
        self.items
            .iter()
            .rposition(|it| it.kind() == Kind::Entry && it.slug() == slug)
    }
}

fn kind_of(kind: BlockKind, head: &[u8]) -> Kind {
    match kind {
        BlockKind::Journal | BlockKind::LaneJournal => {
            if head.starts_with(b"@entry ") {
                Kind::Entry
            } else {
                Kind::Anchor
            }
        }
        BlockKind::Backlog => {
            if head.starts_with(b"@task ") || head.starts_with(b"@task\t") {
                Kind::Task
            } else {
                Kind::Opaque
            }
        }
        BlockKind::Knowledge => {
            if head.starts_with(b"@finding ") || head.starts_with(b"@finding\t") {
                Kind::Finding
            } else {
                Kind::Opaque
            }
        }
    }
}

#[derive(Clone, Debug)]
struct Field {
    label: Vec<u8>,
    value: Vec<u8>,
    block: bool,
    line: usize,
}

#[derive(Default)]
struct Scan {
    fields: Vec<Field>,
    strings: Vec<Vec<u8>>,
}

fn block_field(line: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let rest = line.strip_prefix(b"  ")?;
    if !rest.first().is_some_and(u8::is_ascii_uppercase) {
        return None;
    }
    let mut from = 0;
    while let Some(p) = find_from(rest, b" ::", from) {
        let label = &rest[..p];
        if label
            .iter()
            .all(|&c| c.is_ascii_uppercase() || c == b' ' || c == b'_')
        {
            let after = &rest[p + 3..];
            if after.is_empty() || after.first().is_some_and(|&c| c == b' ' || c == b'\t') {
                let mut first = after;
                while first.first().is_some_and(|&c| c == b' ' || c == b'\t') {
                    first = &first[1..];
                }
                return Some((label.to_vec(), first.to_vec()));
            }
        }
        from = p + 1;
    }
    None
}

fn one_line_field(line: &[u8]) -> Option<(Vec<u8>, Vec<u8>, usize)> {
    let rest = line.strip_prefix(b"  ")?;
    if !rest.first().is_some_and(u8::is_ascii_uppercase) {
        return None;
    }
    let mut i = 0;
    while i < rest.len() && (rest[i].is_ascii_uppercase() || rest[i] == b'_') {
        i += 1;
    }
    if rest.get(i..i + 2) != Some(b": ") {
        return None;
    }
    Some((rest[..i].to_vec(), rest[i + 2..].to_vec(), i + 2))
}

fn find_from(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if hay.len() < needle.len() {
        return None;
    }
    let mut i = from;
    while i + needle.len() <= hay.len() {
        if &hay[i..i + needle.len()] == needle {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn content_end(lines: &[Line], _eofnl: bool, a: usize, b: usize) -> usize {
    let mut e = b;
    while e > a && lines.get(e - 1).is_some_and(|l| is_blank(&l.body)) {
        e -= 1;
    }
    e
}

fn scan(lines: &[Line], a: usize, cend: usize) -> Scan {
    let mut s = Scan::default();
    let mut j = a + 1;
    while j <= cend {
        let t = lines
            .get(j - 1)
            .map(|l| l.body.as_slice())
            .unwrap_or_default();
        if let Some((label, first)) = block_field(t) {
            let hasfirst = !is_blank(&first);
            let mut last = j;
            let mut m = j + 1;
            while m <= cend {
                let l = lines
                    .get(m - 1)
                    .map(|l| l.body.as_slice())
                    .unwrap_or_default();
                if l.starts_with(b"    ") {
                    last = m;
                    m += 1;
                } else if is_blank(l) {
                    m += 1;
                } else {
                    break;
                }
            }
            let mut v = if hasfirst { first } else { Vec::new() };
            for m in j + 1..=last {
                let l = lines
                    .get(m - 1)
                    .map(|l| l.body.as_slice())
                    .unwrap_or_default();
                if m > j + 1 || hasfirst {
                    v.push(b'\n');
                }
                if l.starts_with(b"    ") {
                    v.extend_from_slice(&l[4..]);
                }
            }
            s.fields.push(Field {
                label,
                value: nb(&v),
                block: true,
                line: j,
            });
            j = last + 1;
            continue;
        }
        if let Some((label, v, _)) = one_line_field(t) {
            let mut value = v;
            let mut end = j;
            if (label == b"WHAT" || label == b"OBJECTIVE") && opens_quote(&value) {
                let mut m = j + 1;
                while m <= cend {
                    let l = lines
                        .get(m - 1)
                        .map(|l| l.body.as_slice())
                        .unwrap_or_default();
                    value.push(b'\n');
                    value.extend_from_slice(l);
                    if l.last() == Some(&b'"') {
                        break;
                    }
                    m += 1;
                }
                let m = m.min(cend);
                end = m;
            }
            s.fields.push(Field {
                label,
                value,
                block: false,
                line: j,
            });
            j = end + 1;
            continue;
        }
        if !is_blank(t) {
            s.strings.push(t.to_vec());
        }
        j += 1;
    }
    s
}

fn opens_quote(v: &[u8]) -> bool {
    v.first() == Some(&b'"') && (v.len() == 1 || v.last() != Some(&b'"'))
}

fn p_head(line: &[u8], word: &[u8], it: &mut Item) {
    let mut h = line.to_vec();
    let mut skip = 1 + word.len();
    if h.starts_with(b"@") && h.get(1..skip) == Some(word) {
        h.drain(..skip);
    } else {
        skip = 1;
        h.drain(..skip);
    }
    let mut i = 0;
    while i < h.len() && (h[i] == b' ' || h[i] == b'\t') {
        i += 1;
    }
    h.drain(..i);
    let end = h
        .iter()
        .position(|&c| c == b' ' || c == b'\t')
        .unwrap_or(h.len());
    let id = h[..end].to_vec();
    let ht = trimb(&h[end..]).to_vec();
    it.head = id;
    it.head_text = if ht.is_empty() { None } else { Some(ht) };
}

fn parse_task(lines: &[Line], eofnl: bool, it: &mut Item) {
    let cend = content_end(lines, eofnl, it.head_line, it.end_line);
    let s = scan(lines, it.head_line, cend);
    let mut status: Option<Vec<u8>> = None;
    let mut objective: Option<Vec<u8>> = None;
    let mut refsv: Option<Vec<u8>> = None;
    let mut desc: Option<Vec<u8>> = None;
    let mut crit: Option<Vec<u8>> = None;
    let mut det: Option<Vec<u8>> = None;
    let mut extras: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for f in &s.fields {
        if f.label == b"STATUS" && !f.block && status.is_none() {
            status = Some(f.value.clone());
        } else if f.label == b"OBJECTIVE" && objective.is_none() {
            objective = Some(if f.block {
                f.value.clone()
            } else {
                unq(&f.value)
            });
        } else if f.label == b"REFS" && !f.block && refsv.is_none() {
            refsv = Some(f.value.clone());
        } else if f.label == b"DESCRIPTION" && f.block && desc.is_none() {
            desc = Some(f.value.clone());
        } else if f.label == b"ACCEPTANCE CRITERIA" && f.block && crit.is_none() {
            crit = Some(f.value.clone());
        } else if f.label == b"IMPLEMENTATION DETAILS" && f.block && det.is_none() {
            det = Some(f.value.clone());
        } else {
            extras.push((f.label.clone(), f.value.clone()));
        }
    }
    it.status = Some(status.unwrap_or_else(|| b"TODO".to_vec()));
    it.objective = Some(objective.unwrap_or_default());
    it.refs = refsv.map(|v| list_parse(&v)).unwrap_or_default();
    it.desc = desc;
    it.crit = crit;
    it.det = det;
    it.extra_fields = extras;
    it.extra_lines = s.strings;
    p_head(
        lines
            .get(it.head_line - 1)
            .map(|l| l.body.as_slice())
            .unwrap_or_default(),
        b"task",
        it,
    );
    it.slug = Some(std::mem::take(&mut it.head));
}

fn parse_finding(lines: &[Line], eofnl: bool, it: &mut Item) {
    let cend = content_end(lines, eofnl, it.head_line, it.end_line);
    let s = scan(lines, it.head_line, cend);
    let mut sup: Option<Vec<u8>> = None;
    let mut summ: Option<Vec<u8>> = None;
    let mut refs = Vec::new();
    let mut extras = Vec::new();
    for f in &s.fields {
        if f.label == b"SUPERSEDES" && !f.block && sup.is_none() {
            sup = Some(f.value.clone());
        } else if f.label == b"REF" && !f.block {
            refs.push(unq_both(&f.value));
        } else if f.label == b"SUMMARY" && summ.is_none() {
            summ = Some(f.value.clone());
        } else {
            extras.push((f.label.clone(), f.value.clone()));
        }
    }
    it.summary = Some(summ.unwrap_or_default());
    it.refs = refs;
    it.extra_fields = extras;
    it.extra_lines = s.strings;
    p_head(
        lines
            .get(it.head_line - 1)
            .map(|l| l.body.as_slice())
            .unwrap_or_default(),
        b"finding",
        it,
    );
    it.name = Some(std::mem::take(&mut it.head));
    if let Some(s) = sup {
        let end = s
            .iter()
            .position(|&c| c == b' ' || c == b'\t')
            .unwrap_or(s.len());
        it.sup_name = Some(s[..end].to_vec());
        it.sup_reason = Some(if let Some(p) = s.iter().position(|&c| c == b'(') {
            lastparen(&s[p + 1..]).to_vec()
        } else {
            Vec::new()
        });
    }
}

fn parse_entry(lines: &[Line], eofnl: bool, it: &mut Item) {
    let cend = content_end(lines, eofnl, it.head_line, it.end_line);
    let s = scan(lines, it.head_line, cend);
    let mut last: HashMap<Vec<u8>, usize> = HashMap::new();
    let mut lw = 0;
    for (j, f) in s.fields.iter().enumerate() {
        if !f.block {
            last.insert(f.label.clone(), j);
        }
        if f.label == b"WHAT" {
            lw = j;
        }
    }
    let mut refs = Vec::new();
    let mut extras = Vec::new();
    for (j, f) in s.fields.iter().enumerate() {
        let lab = f.label.as_slice();
        if lab == b"WHAT" && j == lw {
            it.what = Some(if f.block {
                f.value.clone()
            } else {
                unq(&f.value)
            });
        } else if !f.block
            && matches!(
                lab,
                b"ANCHOR" | b"GROUP" | b"RHYTHM" | b"THREAD" | b"STATUS"
            )
            && last.get(lab) == Some(&j)
        {
            match lab {
                b"ANCHOR" => it.anchor = Some(f.value.clone()),
                b"GROUP" => it.group = Some(f.value.clone()),
                b"RHYTHM" => it.rhythm = Some(f.value.clone()),
                b"THREAD" => {
                    it.thread = Some(f.value.clone());
                    it.tline = f.line;
                }
                _ => it.legacy_status = Some(f.value.clone()),
            }
        } else if !f.block && lab == b"KNOWLEDGE" && last.get(lab) == Some(&j) && f.value == b"true"
        {
            it.know = true;
        } else if !f.block && lab == b"REF" {
            refs.push(unq_both(&f.value));
        } else if !f.block && (lab == b"CLOSES" || lab == b"SUPERSEDES") {
            let mut c = parse_closer(&f.value, f.line);
            c.kind = lab.to_vec();
            it.closers.push(c);
        } else {
            extras.push((f.label.clone(), f.value.clone()));
        }
    }
    it.refs = refs;
    it.extra_fields = extras;
    it.extra_lines = s.strings;
    p_head(
        lines
            .get(it.head_line - 1)
            .map(|l| l.body.as_slice())
            .unwrap_or_default(),
        b"entry",
        it,
    );
    it.slug = Some(std::mem::take(&mut it.head));
}

fn parse_closer(v: &[u8], line: usize) -> Closer {
    let p1 = find_from(v, b" - ", 0);
    let p2 = find_from(v, b" (", 0);
    let cut = match (p1, p2) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    };
    let (tpart, rest) = match cut {
        Some(c) => (&v[..c], trimb(&v[c + 1..]).to_vec()),
        None => (v, Vec::new()),
    };
    let mut c = Closer {
        kind: Vec::new(),
        line,
        ..Closer::default()
    };
    let mut xt: Option<Vec<u8>> = None;
    for w in tpart.split(|&b| b == b' ' || b == b'\t') {
        if w.is_empty() {
            continue;
        }
        if is_date_slug(w) {
            c.targets.push(w.to_vec());
        } else {
            xt = Some(match xt {
                Some(mut x) => {
                    x.push(b' ');
                    x.extend_from_slice(w);
                    x
                }
                None => w.to_vec(),
            });
        }
    }
    c.xt = xt;
    if rest.first() == Some(&b'(') {
        let inner = lastparen(&rest[1..]);
        if let Some(vd) = verdict_of(&inner) {
            c.verdict = Some(vd.to_vec());
            c.reason = Some(inner[vd.len() + 2..].to_vec());
        } else if !inner.is_empty() {
            c.reason = Some(inner.to_vec());
        }
    } else if rest.starts_with(b"- ") {
        let r = &rest[2..];
        if !r.is_empty() {
            c.reason = Some(r.to_vec());
        }
    }
    c
}

fn verdict_of(inner: &[u8]) -> Option<&'static [u8]> {
    for v in [
        &b"done"[..],
        b"superseded",
        b"dropped",
        b"folded",
        b"harvested",
        b"discarded",
    ] {
        if inner.starts_with(v) && inner.get(v.len()..v.len() + 2) == Some(b": ") {
            return Some(v);
        }
    }
    None
}

fn parse_anchor(lines: &[Line], eofnl: bool, it: &mut Item) {
    p_head(
        lines
            .get(it.head_line - 1)
            .map(|l| l.body.as_slice())
            .unwrap_or_default(),
        b"anchor",
        it,
    );
    let rest = it.head_text.clone().unwrap_or_default();
    if is_date(&rest) {
        it.adate = Some(rest);
        it.head_text = None;
    } else if let Some((cont, att)) = legacy_anchor(&rest) {
        it.cont = Some(cont);
        it.att = Some(att);
        it.head_text = None;
    }
    it.anchor = Some(std::mem::take(&mut it.head));
    let cend = content_end(lines, eofnl, it.head_line, it.end_line);
    it.extra_lines = (it.head_line + 1..=cend)
        .filter_map(|n| lines.get(n - 1))
        .filter(|l| !is_blank(&l.body))
        .map(|l| l.body.clone())
        .collect();
}

fn parse_opaque(lines: &[Line], eofnl: bool, it: &mut Item) {
    it.head = lines
        .get(it.head_line - 1)
        .map(|l| l.body.clone())
        .unwrap_or_default();
    let cend = content_end(lines, eofnl, it.head_line, it.end_line);
    it.extra_lines = (it.head_line + 1..=cend)
        .filter_map(|n| lines.get(n - 1))
        .map(|l| l.body.clone())
        .collect();
}

fn legacy_anchor(rest: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let p = rest.strip_prefix(b"(\"continues ")?;
    let q = p.windows(14).position(|w| w == b"\", attention: ")?;
    let cont = &p[..q];
    if !cont.starts_with(b"A") || !cont[1..].iter().all(u8::is_ascii_digit) {
        return None;
    }
    if !rest.ends_with(b")") {
        return None;
    }
    let att = &p[q + 14..p.len() - 1];
    Some((cont.to_vec(), unq_both(att)))
}

pub fn is_date(s: &[u8]) -> bool {
    s.len() == 10
        && s[4] == b'-'
        && s[7] == b'-'
        && s[..4].iter().all(u8::is_ascii_digit)
        && s[5..7].iter().all(u8::is_ascii_digit)
        && s[8..10].iter().all(u8::is_ascii_digit)
}

pub fn is_date_slug(s: &[u8]) -> bool {
    if s.len() < 12 || !is_date(&s[..10]) || s[10] != b'-' {
        return false;
    }
    let tail = &s[11..];
    tail.iter()
        .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
        && tail.last().is_some_and(|c| c.is_ascii_alphanumeric())
}

fn unq(v: &[u8]) -> Vec<u8> {
    if v.len() >= 2 && v[0] == b'"' && v[v.len() - 1] == b'"' {
        return v[1..v.len() - 1].to_vec();
    }
    if v.first() == Some(&b'"') {
        return v[1..].to_vec();
    }
    v.to_vec()
}

fn unq_both(v: &[u8]) -> Vec<u8> {
    if v.len() >= 2 && v[0] == b'"' && v[v.len() - 1] == b'"' {
        return v[1..v.len() - 1].to_vec();
    }
    v.to_vec()
}

fn lastparen(s: &[u8]) -> Vec<u8> {
    match s.iter().rposition(|&c| c == b')') {
        Some(p) => s[..p].to_vec(),
        None => s.to_vec(),
    }
}

fn list_parse(v: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    if v.first() == Some(&b'[') && v.last() == Some(&b']') {
        let inner = &v[1..v.len() - 1];
        if is_blank(inner) {
            return out;
        }
        for part in inner.split(|&c| c == b',') {
            out.push(trimb(part).to_vec());
        }
        return out;
    }
    for w in v.split(|&c| c == b' ' || c == b'\t') {
        if !w.is_empty() {
            out.push(w.to_vec());
        }
    }
    out
}

/// The state of one unit.
#[derive(Clone, Debug, Default)]
pub struct State {
    pub status: Vec<u8>,
    pub anchor: Vec<u8>,
    pub has_anchor_line: bool,
    pub objective: Vec<u8>,
    pub repos: Vec<Vec<u8>>,
    pub ref_sessions: Option<Vec<Vec<u8>>>,
    pub extra_fields: Vec<(Vec<u8>, Vec<u8>)>,
    pub extra_lines: Vec<Vec<u8>>,
}

impl State {
    pub fn from_art(a: &Art) -> State {
        let mut st = State::default();
        if !a.present {
            return st;
        }
        let mut keys: Vec<(Vec<u8>, Vec<u8>, usize)> = Vec::new();
        let mut cur = 0usize;
        for (i, l) in a.lines.iter().enumerate() {
            let t = l.body.as_slice();
            if let Some((k, v)) = state_key(t) {
                keys.push((k, v, i + 1));
                cur = keys.len();
                continue;
            }
            if is_blank(t) {
                cur = 0;
                continue;
            }
            if cur > 0 && t.first().is_some_and(|&c| c == b' ' || c == b'\t') {
                keys[cur - 1].1.push(b'\n');
                keys[cur - 1].1.extend_from_slice(t);
                continue;
            }
            st.extra_lines.push(t.to_vec());
        }
        let mut seen: HashMap<Vec<u8>, ()> = HashMap::new();
        for (k, v, line) in keys {
            if k == b"next_action" {
                continue;
            }
            let typed = matches!(
                k.as_slice(),
                b"status" | b"current_anchor" | b"objective" | b"repos" | b"ref_sessions"
            );
            if typed && !seen.contains_key(&k) {
                seen.insert(k.clone(), ());
                match k.as_slice() {
                    b"status" => st.status = v,
                    b"current_anchor" => {
                        st.anchor = v;
                        st.has_anchor_line = true;
                    }
                    b"objective" => st.objective = unq(&v),
                    b"repos" => st.repos = list_parse(&v),
                    _ => st.ref_sessions = Some(list_parse(&v)),
                }
                let _ = line;
                continue;
            }
            st.extra_fields.push((k, v));
        }
        st
    }

    pub fn active(&self) -> bool {
        let t = self
            .status
            .iter()
            .copied()
            .filter(|&c| c != b'\r')
            .collect::<Vec<_>>();
        let s = trim_start_tab(&t);
        trimb(s) == b"ACTIVE"
    }

    pub fn text(&self) -> Vec<u8> {
        let mut o = Vec::new();
        for l in &self.extra_lines {
            o.extend_from_slice(l);
            o.push(b'\n');
        }
        o.extend_from_slice(&crate::text::q_join(&[b"status: ", &self.status, b"\n"]));
        o.extend_from_slice(&crate::text::q_join(&[
            b"current_anchor: ",
            &self.anchor,
            b"\n",
        ]));
        o.extend_from_slice(&crate::text::q_join(&[
            b"objective: \"",
            &self.objective,
            b"\"\n",
        ]));
        o.extend_from_slice(&crate::text::q_join(&[
            b"repos: [",
            &c_join(&self.repos, b", "),
            b"]\n",
        ]));
        if let Some(rs) = &self.ref_sessions {
            o.extend_from_slice(&crate::text::q_join(&[
                b"ref_sessions: [",
                &c_join(rs, b", "),
                b"]\n",
            ]));
        }
        for (k, v) in &self.extra_fields {
            o.extend_from_slice(&crate::text::q_join(&[k, b": ", v, b"\n"]));
        }
        o
    }
}

fn trim_start_tab(s: &[u8]) -> &[u8] {
    let mut i = 0;
    while i < s.len() && (s[i] == b' ' || s[i] == b'\t') {
        i += 1;
    }
    &s[i..]
}

fn state_key(t: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let mut i = 0;
    while i < t.len() && (t[i].is_ascii_lowercase() || t[i] == b'_') {
        i += 1;
    }
    if i == 0 || t.get(i) != Some(&b':') {
        return None;
    }
    let k = t[..i].to_vec();
    let mut v = &t[i + 1..];
    if v.first() == Some(&b' ') {
        v = &v[1..];
    }
    Some((k, v.to_vec()))
}

/// c_join: the values joined by `sep`.
pub fn c_join(v: &[Vec<u8>], sep: &[u8]) -> Vec<u8> {
    let mut o = Vec::new();
    for (i, x) in v.iter().enumerate() {
        if i > 0 {
            o.extend_from_slice(sep);
        }
        o.extend_from_slice(x);
    }
    o
}

fn c_sep(next: Option<Kind>) -> &'static [u8] {
    match next {
        Some(k) if k != Kind::Anchor => b"\n",
        _ => b"",
    }
}

fn c_block(label: &[u8], v: &[u8]) -> Vec<u8> {
    let mut o = Vec::new();
    o.extend_from_slice(&crate::text::q_join(&[b"  ", label, b" ::\n"]));
    if v.is_empty() {
        return o;
    }
    for part in v.split(|&c| c == b'\n') {
        if !part.is_empty() {
            o.extend_from_slice(b"    ");
            o.extend_from_slice(part);
        }
        o.push(b'\n');
    }
    o
}

fn c_quoted(label: &[u8], v: &[u8]) -> Vec<u8> {
    if v.contains(&b'\n') {
        return c_block(label, v);
    }
    crate::text::q_join(&[b"  ", label, b": \"", v, b"\"\n"])
}

fn c_xfield(k: &[u8], v: &[u8]) -> Vec<u8> {
    if v.contains(&b'\n') || ((k == b"WHAT" || k == b"OBJECTIVE") && opens_quote(v)) {
        return c_block(k, v);
    }
    crate::text::q_join(&[b"  ", k, b": ", v, b"\n"])
}

fn c_head(word: &[u8], id: &[u8], ht: Option<&[u8]>) -> Vec<u8> {
    let mut o = crate::text::q_join(&[b"@", word, b" ", id]);
    if let Some(h) = ht.filter(|h| !h.is_empty()) {
        o.push(b' ');
        o.extend_from_slice(h);
    }
    o.push(b'\n');
    o
}

fn closer_line(c: &Closer) -> Vec<u8> {
    let mut o = crate::text::q_join(&[b"  ", &c.kind, b": ", &c_join(&c.targets, b" ")]);
    if let Some(xt) = c.xt.as_deref().filter(|x| !x.is_empty()) {
        if !c.targets.is_empty() {
            o.push(b' ');
        }
        o.extend_from_slice(xt);
    }
    if let Some(v) = &c.verdict {
        o.extend_from_slice(&crate::text::q_join(&[
            b" (",
            v,
            b": ",
            c.reason.as_deref().unwrap_or_default(),
            b")",
        ]));
    } else if let Some(r) = &c.reason {
        o.extend_from_slice(&crate::text::q_join(&[b" (", r, b")"]));
    }
    o
}

pub fn item_lines(it: &Item) -> Vec<u8> {
    match it.kind() {
        Kind::Task => {
            let mut o = c_head(b"task", it.slug(), it.head_text.as_deref());
            for l in &it.extra_lines {
                o.extend_from_slice(l);
                o.push(b'\n');
            }
            o.extend_from_slice(&crate::text::q_join(&[b"  STATUS: ", it.status(), b"\n"]));
            o.extend_from_slice(&c_quoted(
                b"OBJECTIVE",
                it.objective.as_deref().unwrap_or_default(),
            ));
            if !it.refs.is_empty() {
                o.extend_from_slice(&crate::text::q_join(&[
                    b"  REFS: [",
                    &c_join(&it.refs, b", "),
                    b"]\n",
                ]));
            }
            if let Some(d) = &it.desc {
                o.extend_from_slice(&c_block(b"DESCRIPTION", d));
            }
            if let Some(d) = &it.crit {
                o.extend_from_slice(&c_block(b"ACCEPTANCE CRITERIA", d));
            }
            if let Some(d) = &it.det {
                o.extend_from_slice(&c_block(b"IMPLEMENTATION DETAILS", d));
            }
            for (k, v) in &it.extra_fields {
                o.extend_from_slice(&c_xfield(k, v));
            }
            o
        }
        Kind::Finding => {
            let mut o = c_head(b"finding", it.name(), it.head_text.as_deref());
            for l in &it.extra_lines {
                o.extend_from_slice(l);
                o.push(b'\n');
            }
            if let Some(n) = &it.sup_name {
                o.extend_from_slice(&crate::text::q_join(&[
                    b"  SUPERSEDES: ",
                    n,
                    b" (",
                    it.sup_reason.as_deref().unwrap_or_default(),
                    b")\n",
                ]));
            }
            for r in &it.refs {
                o.extend_from_slice(&crate::text::q_join(&[b"  REF: \"", r, b"\"\n"]));
            }
            o.extend_from_slice(&c_block(
                b"SUMMARY",
                it.summary.as_deref().unwrap_or_default(),
            ));
            for (k, v) in &it.extra_fields {
                o.extend_from_slice(&c_xfield(k, v));
            }
            o
        }
        Kind::Entry => {
            let mut o = c_head(b"entry", it.slug(), it.head_text.as_deref());
            for l in &it.extra_lines {
                o.extend_from_slice(l);
                o.push(b'\n');
            }
            for (k, v) in &it.extra_fields {
                o.extend_from_slice(&c_xfield(k, v));
            }
            if let Some(a) = &it.anchor {
                o.extend_from_slice(&crate::text::q_join(&[b"  ANCHOR: ", a, b"\n"]));
            }
            if let Some(s) = &it.legacy_status {
                o.extend_from_slice(&crate::text::q_join(&[b"  STATUS: ", s, b"\n"]));
            }
            if let Some(w) = &it.what {
                o.extend_from_slice(&c_quoted(b"WHAT", w));
            }
            if let Some(v) = &it.group {
                o.extend_from_slice(&crate::text::q_join(&[b"  GROUP: ", v, b"\n"]));
            }
            if let Some(v) = &it.rhythm {
                o.extend_from_slice(&crate::text::q_join(&[b"  RHYTHM: ", v, b"\n"]));
            }
            if let Some(v) = &it.thread {
                o.extend_from_slice(&crate::text::q_join(&[b"  THREAD: ", v, b"\n"]));
            }
            for r in &it.refs {
                o.extend_from_slice(&crate::text::q_join(&[b"  REF: \"", r, b"\"\n"]));
            }
            for c in &it.closers {
                o.extend_from_slice(&closer_line(c));
                o.push(b'\n');
            }
            if it.know {
                o.extend_from_slice(b"  KNOWLEDGE: true\n");
            }
            o
        }
        Kind::Anchor => {
            let mut o = if let Some(d) = &it.adate {
                crate::text::q_join(&[
                    b"@anchor ",
                    it.anchor.as_deref().unwrap_or_default(),
                    b" ",
                    d,
                    b"\n",
                ])
            } else if let (Some(c), Some(a)) = (&it.cont, &it.att) {
                crate::text::q_join(&[
                    b"@anchor ",
                    it.anchor.as_deref().unwrap_or_default(),
                    b" (\"continues ",
                    c,
                    b"\", attention: ",
                    a,
                    b")\n",
                ])
            } else {
                c_head(
                    b"anchor",
                    it.anchor.as_deref().unwrap_or_default(),
                    it.head_text.as_deref(),
                )
            };
            for l in &it.extra_lines {
                o.extend_from_slice(l);
                o.push(b'\n');
            }
            o
        }
        Kind::Opaque => {
            let mut o = it.head.clone();
            o.push(b'\n');
            for l in &it.extra_lines {
                o.extend_from_slice(l);
                o.push(b'\n');
            }
            o
        }
    }
}

pub fn item_text(it: &Item, next: Option<Kind>) -> Vec<u8> {
    let mut o = item_lines(it);
    o.extend_from_slice(c_sep(next));
    o
}

pub fn next_kind(a: &Art, i: usize) -> Option<Kind> {
    a.items.get(i + 1).map(|it| it.kind())
}

pub fn last_event(a: &Art) -> Option<Vec<u8>> {
    if !a.present {
        return None;
    }
    for l in a.lines.iter().rev() {
        let s = l.body.as_slice();
        if let Some(rest) = s.strip_prefix(b"@entry ") {
            let h = rest.trim_ascii_start();
            let end = h
                .iter()
                .position(|&c| c == b' ' || c == b'\t')
                .unwrap_or(h.len());
            let d = &h[..end.min(10)];
            return is_date(d).then(|| d.to_vec());
        }
        if let Some(rest) = s.strip_prefix(b"@anchor ") {
            let h = rest.trim_ascii_start();
            let end = h
                .iter()
                .position(|&c| c == b' ' || c == b'\t')
                .unwrap_or(h.len());
            let h = h[end..].trim_ascii();
            return is_date(h).then(|| h.to_vec());
        }
    }
    None
}

pub fn state_json(u: &[u8], st: &State) -> Vec<u8> {
    let mut o = b"{\"unit\":".to_vec();
    o.extend_from_slice(&jstr(u));
    o.extend_from_slice(&crate::text::q_join(&[
        b",\"status\":",
        &jstr(&st.status),
        b",\"current_anchor\":",
        &jstr(&st.anchor),
        b",\"objective\":",
        &jstr(&st.objective),
    ]));
    o.extend_from_slice(&crate::text::q_join(&[
        b",\"repos\":[",
        &jstr_list(&st.repos),
        b"]",
    ]));
    match &st.ref_sessions {
        Some(rs) => o.extend_from_slice(&crate::text::q_join(&[
            b",\"ref_sessions\":[",
            &jstr_list(rs),
            b"]",
        ])),
        None => o.extend_from_slice(b",\"ref_sessions\":null"),
    }
    o.extend_from_slice(b",\"extra_fields\":");
    o.extend_from_slice(&kv_json(&st.extra_fields));
    o.extend_from_slice(b",\"extra_lines\":");
    o.extend_from_slice(&str_list_json(&st.extra_lines));
    o.push(b'}');
    o
}

pub fn jstr_list(v: &[Vec<u8>]) -> Vec<u8> {
    v.iter()
        .map(|x| jstr(x))
        .collect::<Vec<_>>()
        .join(&b',')
        .to_vec()
}

pub fn str_list_json(v: &[Vec<u8>]) -> Vec<u8> {
    let mut o = vec![b'['];
    o.extend_from_slice(&jstr_list(v));
    o.push(b']');
    o
}

pub fn kv_json(v: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
    let mut o = vec![b'['];
    for (i, (k, val)) in v.iter().enumerate() {
        if i > 0 {
            o.push(b',');
        }
        o.extend_from_slice(&crate::text::q_join(&[
            b"{\"key\":",
            &jstr(k),
            b",\"value\":",
            &jstr(val),
            b"}",
        ]));
    }
    o.push(b']');
    o
}

fn tail_json(it: &Item, extras: bool) -> Vec<u8> {
    let mut o = Vec::new();
    if extras {
        o.extend_from_slice(b",\"extra_fields\":");
        o.extend_from_slice(&kv_json(&it.extra_fields));
    }
    o.extend_from_slice(b",\"head_text\":");
    o.extend_from_slice(&jstr_opt(it.head_text.as_deref()));
    o.extend_from_slice(b",\"extra_lines\":");
    o.extend_from_slice(&str_list_json(&it.extra_lines));
    o
}

fn next_json(a: &Art, i: usize) -> Vec<u8> {
    match next_kind(a, i) {
        Some(k) => jstr(match k {
            Kind::Task => b"task",
            Kind::Finding => b"finding",
            Kind::Entry => b"entry",
            Kind::Anchor => b"anchor",
            Kind::Opaque => b"opaque",
        }),
        None => b"null".to_vec(),
    }
}

pub fn task_json(a: &Art, i: usize) -> Vec<u8> {
    let it = &a.items[i];
    let mut o = crate::text::q_join(&[
        b"{\"slug\":",
        &jstr(it.slug()),
        b",\"ordinal\":",
        (i + 1).to_string().as_bytes(),
        b",\"status\":",
        &jstr(it.status()),
        b",\"objective\":",
        &jstr(it.objective.as_deref().unwrap_or_default()),
        b",\"refs\":[",
        &jstr_list(&it.refs),
        b"]",
        b",\"description\":",
        &jstr_opt(it.desc.as_deref()),
        b",\"criteria\":",
        &jstr_opt(it.crit.as_deref()),
        b",\"details\":",
        &jstr_opt(it.det.as_deref()),
    ]);
    o.extend_from_slice(&tail_json(it, true));
    o.extend_from_slice(b",\"next\":");
    o.extend_from_slice(&next_json(a, i));
    o.push(b'}');
    o
}

pub fn taskitem_json(it: &Item) -> Vec<u8> {
    crate::text::q_join(&[
        b"{\"slug\":",
        &jstr(it.slug()),
        b",\"status\":",
        &jstr(it.status()),
        b",\"objective\":",
        &jstr(it.objective.as_deref().unwrap_or_default()),
        b"}",
    ])
}

pub fn opaque_json(a: &Art, i: usize) -> Vec<u8> {
    let it = &a.items[i];
    let mut o = crate::text::q_join(&[
        b"{\"kind\":\"opaque\",\"seq\":",
        (i + 1).to_string().as_bytes(),
        b",\"head\":",
        &jstr(&it.head),
        b",\"lines\":",
        &str_list_json(&it.extra_lines),
        b",\"next\":",
    ]);
    o.extend_from_slice(&next_json(a, i));
    o.push(b'}');
    o
}

pub fn finding_json(a: &Art, i: usize) -> Vec<u8> {
    let it = &a.items[i];
    let sb = a.successor(it.name());
    let sup = match &it.sup_name {
        Some(n) => crate::text::q_join(&[
            b"{\"name\":",
            &jstr(n),
            b",\"reason\":",
            &jstr(it.sup_reason.as_deref().unwrap_or_default()),
            b"}",
        ]),
        None => b"null".to_vec(),
    };
    let mut o = crate::text::q_join(&[
        b"{\"name\":",
        &jstr(it.name()),
        b",\"ordinal\":",
        (i + 1).to_string().as_bytes(),
        b",\"supersedes\":",
        &sup,
        b",\"refs\":[",
        &jstr_list(&it.refs),
        b"]",
        b",\"summary\":",
        &jstr(it.summary.as_deref().unwrap_or_default()),
    ]);
    o.extend_from_slice(&tail_json(it, true));
    o.extend_from_slice(b",\"superseded_by\":");
    o.extend_from_slice(&jstr_opt(sb));
    o.extend_from_slice(b",\"active\":");
    o.extend_from_slice(jbool(sb.is_none()));
    o.extend_from_slice(b",\"next\":");
    o.extend_from_slice(&next_json(a, i));
    o.push(b'}');
    o
}

pub fn findingitem_json(a: &Art, it: &Item) -> Vec<u8> {
    let sb = a.successor(it.name());
    crate::text::q_join(&[
        b"{\"name\":",
        &jstr(it.name()),
        b",\"summary\":",
        &jstr(it.summary.as_deref().unwrap_or_default()),
        b",\"refs\":[",
        &jstr_list(&it.refs),
        b"]",
        b",\"supersedes\":",
        &jstr_opt(it.sup_name.as_deref()),
        b",\"active\":",
        jbool(sb.is_none()),
        b"}",
    ])
}

pub fn closer_json(c: &Closer) -> Vec<u8> {
    crate::text::q_join(&[
        b"{\"kind\":",
        &jstr(&c.kind),
        b",\"targets\":[",
        &jstr_list(&c.targets),
        b"]",
        b",\"verdict\":",
        &jstr_opt(c.verdict.as_deref()),
        b",\"reason\":",
        &jstr_opt(c.reason.as_deref()),
        b",\"extra_text\":",
        &jstr_opt(c.xt.as_deref()),
        b"}",
    ])
}

fn closers_json(it: &Item) -> Vec<u8> {
    let mut o = vec![b'['];
    for (i, c) in it.closers.iter().enumerate() {
        if i > 0 {
            o.push(b',');
        }
        o.extend_from_slice(&closer_json(c));
    }
    o.push(b']');
    o
}

pub fn entry_core(a: &Art, i: usize) -> Vec<u8> {
    let it = &a.items[i];
    let mut o = crate::text::q_join(&[
        b"\"slug\":",
        &jstr(it.slug()),
        b",\"occurrence\":",
        it.occurrence.to_string().as_bytes(),
        b",\"seq\":",
        (i + 1).to_string().as_bytes(),
        b",\"anchor\":",
        &jstr_opt(it.anchor.as_deref()),
        b",\"what\":",
        &jstr_opt(it.what.as_deref()),
        b",\"group\":",
        &jstr_opt(it.group.as_deref()),
        b",\"rhythm\":",
        &jstr_opt(it.rhythm.as_deref()),
        b",\"knowledge\":",
        jbool(it.know),
        b",\"thread\":",
        &jstr_opt(it.thread.as_deref()),
        b",\"legacy_status\":",
        &jstr_opt(it.legacy_status.as_deref()),
        b",\"refs\":[",
        &jstr_list(&it.refs),
        b"]",
        b",\"closers\":",
        &closers_json(it),
    ]);
    o.extend_from_slice(&tail_json(it, true));
    o
}

pub fn entry_json(a: &Art, i: usize, with_closed: bool) -> Vec<u8> {
    let it = &a.items[i];
    let mut o = b"{\"kind\":\"entry\",".to_vec();
    o.extend_from_slice(&entry_core(a, i));
    if with_closed {
        if it.closed_by == 0 {
            o.extend_from_slice(b",\"closed\":false,\"closed_by\":null,\"close_reason\":null");
        } else {
            let c = &a.items[it.closed_by - 1].closers[it.closed_by_closer - 1];
            let reason = match (&c.verdict, &c.reason) {
                (Some(v), Some(r)) => crate::text::q_join(&[v, b": ", r]),
                (None, Some(r)) => r.clone(),
                _ => Vec::new(),
            };
            o.extend_from_slice(&crate::text::q_join(&[
                b",\"closed\":true,\"closed_by\":",
                &jstr(a.items[it.closed_by - 1].slug()),
                b",\"close_reason\":",
                &jstr(if c.verdict.is_some() || c.reason.is_some() {
                    &reason
                } else {
                    b""
                }),
            ]));
        }
    }
    o.extend_from_slice(b",\"next\":");
    o.extend_from_slice(&next_json(a, i));
    o.push(b'}');
    o
}

pub fn laneentry_json(a: &Art, i: usize, lane: &[u8]) -> Vec<u8> {
    let mut o = b"{\"kind\":\"entry\",\"lane\":".to_vec();
    o.extend_from_slice(&jstr(lane));
    o.push(b',');
    o.extend_from_slice(&entry_core(a, i));
    o.extend_from_slice(b",\"next\":");
    o.extend_from_slice(&next_json(a, i));
    o.push(b'}');
    o
}

pub fn anchor_json(a: &Art, i: usize) -> Vec<u8> {
    let it = &a.items[i];
    let mut o = crate::text::q_join(&[
        b"{\"kind\":\"anchor\",\"seq\":",
        (i + 1).to_string().as_bytes(),
        b",\"anchor\":",
        &jstr(it.anchor.as_deref().unwrap_or_default()),
        b",\"date\":",
        &jstr_opt(it.adate.as_deref()),
        b",\"continues\":",
        &jstr_opt(it.cont.as_deref()),
        b",\"attention\":",
        &jstr_opt(it.att.as_deref()),
    ]);
    o.extend_from_slice(&tail_json(it, false));
    o.extend_from_slice(b",\"next\":");
    o.extend_from_slice(&next_json(a, i));
    o.push(b'}');
    o
}

pub fn entryitem_json(it: &Item) -> Vec<u8> {
    crate::text::q_join(&[
        b"{\"slug\":",
        &jstr(it.slug()),
        b",\"occurrence\":",
        it.occurrence.to_string().as_bytes(),
        b",\"anchor\":",
        &jstr_opt(it.anchor.as_deref()),
        b",\"what\":",
        &jstr_opt(it.what.as_deref()),
        b",\"group\":",
        &jstr_opt(it.group.as_deref()),
        b",\"rhythm\":",
        &jstr_opt(it.rhythm.as_deref()),
        b"}",
    ])
}

pub fn board_json(u: &[u8], backlog: &Art, journal: &Art, with_rhythm: bool) -> Vec<u8> {
    let mut o = crate::text::q_join(&[
        b"{\"unit\":",
        &jstr(u),
        b",\"backlog_present\":",
        jbool(backlog.preamble.is_some()),
        b",\"live\":[",
    ]);
    let mut first = true;
    let mut threads: Vec<Vec<u8>> = Vec::new();
    for (i, it) in journal.items.iter().enumerate() {
        if it.kind() != Kind::Entry || it.closed_by != 0 {
            continue;
        }
        if !first {
            o.push(b',');
        }
        first = false;
        o.extend_from_slice(&entry_json(journal, i, false));
        if let Some(t) = it.thread.as_deref().filter(|t| *t != b"none") {
            threads.push(crate::text::q_join(&[
                b"{\"slug\":",
                &jstr(it.slug()),
                b",\"anchor\":",
                &jstr(it.anchor.as_deref().unwrap_or_default()),
                b",\"thread\":",
                &jstr(t),
                b"}",
            ]));
        }
    }
    o.extend_from_slice(b"],\"open_tasks\":[");
    let mut first = true;
    for it in &backlog.items {
        if it.kind() == Kind::Task && it.status() != b"DONE" {
            if !first {
                o.push(b',');
            }
            first = false;
            o.extend_from_slice(&jstr(it.slug()));
        }
    }
    o.extend_from_slice(b"],\"open_threads\":[");
    for (i, t) in threads.iter().enumerate() {
        if i > 0 {
            o.push(b',');
        }
        o.extend_from_slice(t);
    }
    o.push(b']');
    if with_rhythm {
        let last = journal
            .items
            .iter()
            .rposition(|it| it.kind() == Kind::Entry && it.rhythm.is_some());
        o.extend_from_slice(b",\"rhythm\":");
        match last {
            Some(i) => o.extend_from_slice(&crate::text::q_join(&[
                b"{\"slug\":",
                &jstr(journal.items[i].slug()),
                b",\"stamp\":",
                &jstr(journal.items[i].rhythm.as_deref().unwrap_or_default()),
                b"}",
            ])),
            None => o.extend_from_slice(b"null"),
        }
    }
    o.push(b'}');
    o
}

pub fn backlog_json(a: &Art) -> Vec<u8> {
    let mut o = b"{\"preamble\":".to_vec();
    o.extend_from_slice(&jstr_opt(a.preamble.as_deref()));
    o.extend_from_slice(b",\"tasks\":[");
    for (i, it) in a.items.iter().enumerate() {
        if i > 0 {
            o.push(b',');
        }
        if it.kind() == Kind::Task {
            o.extend_from_slice(&task_json(a, i));
        } else {
            o.extend_from_slice(&opaque_json(a, i));
        }
    }
    o.extend_from_slice(b"]}");
    o
}

pub fn knowledge_json(a: &Art) -> Vec<u8> {
    let mut o = b"{\"preamble\":".to_vec();
    o.extend_from_slice(&jstr_opt(a.preamble.as_deref()));
    o.extend_from_slice(b",\"findings\":[");
    for (i, it) in a.items.iter().enumerate() {
        if i > 0 {
            o.push(b',');
        }
        if it.kind() == Kind::Finding {
            o.extend_from_slice(&finding_json(a, i));
        } else {
            o.extend_from_slice(&opaque_json(a, i));
        }
    }
    o.extend_from_slice(b"]}");
    o
}

/// A document's content as one JSON string, or null.
pub fn doc_json(a: &Art) -> Vec<u8> {
    if !a.present {
        return b"null".to_vec();
    }
    let value = crate::text::value_of(&a.lines, a.eofnl);
    jstr(&value)
}
