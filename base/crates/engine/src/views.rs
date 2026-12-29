//! The record's text views in process: a storage answer flattened to path lines and
//! printed as one of the module's text forms (the load, the board, the audit, the lists, the
//! shows, the search, a resolve, the lane documents). The views read the same flattened answer
//! the shell renderer read, so a record prints the same bytes on every backend.

use std::collections::{BTreeSet, HashMap};

/// Byte strings joined without a separator.
macro_rules! cat {
    ($($x:expr),* $(,)?) => {{
        let mut v: Vec<u8> = Vec::new();
        $( v.extend_from_slice($x); )*
        v
    }};
}

/// One flattened path: the flavour its separator marks and the text after it.
#[derive(Clone, Copy, PartialEq)]
enum Val {
    Str,
    Arr,
    Null,
    Bool,
    Num,
}

/// The flattened answer, keyed by path, with the value text as the flattener wrote it.
pub struct Flat {
    v: HashMap<Vec<u8>, (Val, Vec<u8>)>,
}

impl Flat {
    /// The path lines the storage flattener prints, read as json.awk's reader read them.
    pub fn new(flat: &[u8]) -> Flat {
        let mut v = HashMap::new();
        for line in ctx_storage::json::lines(flat) {
            let Some(pos) = line.iter().position(|&c| matches!(c, b'=' | b':' | b'#')) else {
                continue;
            };
            let tail = &line[pos + 1..];
            let val = match (line[pos], tail) {
                (b'=', _) => Val::Str,
                (b'#', _) => Val::Arr,
                (_, b"null") => Val::Null,
                (_, b"true" | b"false") => Val::Bool,
                _ => Val::Num,
            };
            v.insert(line[..pos].to_vec(), (val, tail.to_vec()));
        }
        Flat { v }
    }

    /// A path's text, the same read the views make.
    pub fn field(&self, p: &[u8]) -> Vec<u8> {
        self.sv(p)
    }

    /// Every path under a prefix with its value text, for a caller that sums an answer.
    pub fn entries(&self, prefix: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)> {
        let mut v: Vec<(Vec<u8>, Vec<u8>)> = self
            .v
            .iter()
            .filter(|(k, _)| k.starts_with(prefix))
            .map(|(k, e)| (k.clone(), e.1.clone()))
            .collect();
        v.sort();
        v
    }

    fn ex(&self, p: &[u8]) -> bool {
        self.v.contains_key(p)
    }

    fn raw(&self, p: &[u8]) -> Option<&(Val, Vec<u8>)> {
        self.v.get(p)
    }

    fn num(&self, p: &[u8]) -> Vec<u8> {
        self.raw(p).map(|v| v.1.clone()).unwrap_or_default()
    }

    /// znull: the path answered null as an object of its own (an object prints no line).
    fn znull(&self, p: &[u8]) -> bool {
        matches!(self.raw(p), Some((Val::Null, _)))
    }

    fn nul(&self, p: &[u8]) -> bool {
        matches!(self.raw(p), None | Some((Val::Null, _)))
    }

    /// nn: an array's count, 0 for every other path.
    fn nn(&self, p: &[u8]) -> usize {
        match self.raw(p) {
            Some((Val::Arr, t)) => String::from_utf8_lossy(t).parse().unwrap_or(0),
            _ => 0,
        }
    }

    fn bv(&self, p: &[u8]) -> bool {
        matches!(self.raw(p), Some((_, t)) if t == b"true")
    }

    /// sv: a string path's text, empty when absent or null.
    fn sv(&self, p: &[u8]) -> Vec<u8> {
        match self.raw(p) {
            Some((Val::Null, _)) | None => Vec::new(),
            Some((_, t)) => unesc(t),
        }
    }
}

/// The member prefix of a path: "" at the root, "<path>." below it.
fn d(p: &[u8]) -> Vec<u8> {
    if p.is_empty() {
        Vec::new()
    } else {
        cat!(p, b".")
    }
}

fn kid(p: &[u8], k: &[u8]) -> Vec<u8> {
    cat!(&d(p), k)
}

fn idx(p: &[u8], i: usize) -> Vec<u8> {
    cat!(&d(p), i.to_string().as_bytes())
}

/// The text of a payload-escaped value: a backslash pair as one backslash, then \n, \t, \r.
fn unesc(v: &[u8]) -> Vec<u8> {
    if !v.contains(&b'\\') {
        return v.to_vec();
    }
    let mut s = replace(v, b"\\\\", b"\x1c");
    s = replace(&s, b"\\n", b"\n");
    s = replace(&s, b"\\t", b"\t");
    s = replace(&s, b"\\r", b"\r");
    replace(&s, b"\x1c", b"\\")
}

/// Every non-overlapping occurrence of needle replaced; an empty needle changes nothing.
fn replace(hay: &[u8], needle: &[u8], with: &[u8]) -> Vec<u8> {
    if needle.is_empty() {
        return hay.to_vec();
    }
    let mut o = Vec::with_capacity(hay.len());
    let mut i = 0;
    while i < hay.len() {
        if hay[i..].starts_with(needle) {
            o.extend_from_slice(with);
            i += needle.len();
        } else {
            o.push(hay[i]);
            i += 1;
        }
    }
    o
}

/// The caller's inputs beyond the answer, as the shell views read the environment.
#[derive(Default)]
pub struct Inputs {
    pub view: Vec<u8>,
    pub compress: bool,
    pub unit: Vec<u8>,
    pub query: Vec<u8>,
    pub kind: Vec<u8>,
    pub claim: Vec<u8>,
    pub miss: Vec<u8>,
    pub path: Vec<u8>,
    pub repo: Vec<u8>,
    pub has_repo: bool,
    /// The storage descriptor's search mode names, comma joined, for the diagnose view.
    pub modes: Vec<u8>,
    /// The load's selection, the core's answer as data: the picks the load view applies and the
    /// counts its footers print. `None` renders every block whole.
    pub selection: Option<ctx_core::load::Selection>,
}

/// The rendered run: its stdout, the warnings it printed, and its exit code.
pub struct Rendered {
    pub out: Vec<u8>,
    pub err: Vec<u8>,
    pub rc: i32,
}

/// A run's refusal: the crate's one carrier, the exit code and the one stderr line.
pub use ctx_record::store::Fail as Refusal;

/// The view named by the inputs, rendered over the flattened answer.
///
/// # Errors
///
/// Returns a [`Refusal`], the crate's one carrier, when the view is unknown or a resolve finds
/// no matching record.
pub fn render(flat: &[u8], inp: &Inputs) -> Result<Rendered, Refusal> {
    let mut r = Renderer {
        f: Flat::new(flat),
        out: Vec::new(),
        err: Vec::new(),
        rc: 0,
        tagged: false,
        sec: Vec::new(),
        zp: Vec::new(),
        view: inp.view.clone(),
        inp,
    };
    r.run()
}

struct Renderer<'a> {
    f: Flat,
    out: Vec<u8>,
    err: Vec<u8>,
    rc: i32,
    tagged: bool,
    sec: Vec<u8>,
    zp: Vec<u8>,
    view: Vec<u8>,
    inp: &'a Inputs,
}

impl Renderer<'_> {
    fn run(&mut self) -> Result<Rendered, Refusal> {
        let zi = self.f.sv(b"unit");
        if self.inp.compress && (self.view == b"board" || self.view == b"load") && !zi.is_empty() {
            self.zp = cat!(b"unit#", &zi, b"/");
        }
        let view = self.view.clone();
        match view.as_slice() {
            b"board" => self.v_board(b""),
            b"load" => self.v_load(),
            b"refload" => self.v_refload(),
            b"audit" => self.v_audit(),
            b"close" => self.v_close(),
            b"active" => self.v_active(),
            b"list_all" => self.v_list_all(),
            b"refs_to" => self.v_refs_to(),
            b"transfer" => self.v_transfer(),
            b"diagnose" => self.v_diagnose(),
            b"health" => self.v_health(),
            b"closure" => self.v_closure(),
            b"task_list" => self.v_task_list(),
            b"task_show" => {
                let t = self.block(b"task", b"task");
                self.put(&t);
            }
            b"entry_show" => {
                let t = self.block(b"entry", b"entry");
                self.put(&t);
            }
            b"entry_list" => self.v_entry_list(),
            b"finding_show" => self.v_finding_show(),
            b"finding_list" => self.v_finding_list(),
            b"search" => self.v_search(),
            b"resolve" => self.v_resolve()?,
            b"lane_doc" => self.v_lane_doc(),
            b"lane_journal" => self.v_lane_journal(),
            b"state" => {
                let p = self.inp.path.clone();
                let t = self.c_state(&p);
                self.put(&t);
            }
            b"field" => {
                let p = self.inp.path.clone();
                let v = self.f.sv(&p);
                self.out.extend_from_slice(&v);
            }
            other => {
                return Err(Refusal {
                    stderr: cat!(b"views: error: unknown view '", other, b"'\n"),
                    rc: 1,
                })
            }
        }
        Ok(Rendered {
            out: std::mem::take(&mut self.out),
            err: std::mem::take(&mut self.err),
            rc: self.rc,
        })
    }

    // ---- the flat output ----

    fn put(&mut self, text: &[u8]) {
        let text = if self.zp.is_empty() {
            text.to_vec()
        } else {
            replace(text, &self.zp, b"~/")
        };
        if !self.tagged {
            self.out.extend_from_slice(&text);
            return;
        }
        if text.is_empty() {
            return;
        }
        let mut lines: Vec<&[u8]> = text.split(|&c| c == b'\n').collect();
        if lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop();
        }
        for l in lines {
            self.out
                .extend_from_slice(&cat!(&self.sec, b"\t", l, b"\n"));
        }
    }

    fn putl(&mut self, text: &[u8]) {
        if text.is_empty() {
            return;
        }
        let mut t = text.to_vec();
        if t.last() != Some(&b'\n') {
            t.push(b'\n');
        }
        self.put(&t);
    }

    fn line(&mut self, s: &[u8]) {
        let t = cat!(s, b"\n");
        self.put(&t);
    }

    fn warn(&mut self, s: &[u8]) {
        self.err.extend_from_slice(&cat!(s, b"\n"));
    }

    fn fail(&mut self, s: &[u8]) -> Refusal {
        Refusal {
            stderr: cat!(s, b"\n"),
            rc: 1,
        }
    }

    // ---- the canonical lines ----

    fn list_join(&self, p: &[u8], sep: &[u8]) -> Vec<u8> {
        let mut o = Vec::new();
        for i in 1..=self.f.nn(p) {
            if i > 1 {
                o.extend_from_slice(sep);
            }
            o.extend_from_slice(&self.f.sv(&idx(p, i)));
        }
        o
    }

    fn c_block(&self, label: &[u8], v: &[u8]) -> Vec<u8> {
        let mut o = cat!(b"  ", label, b" ::\n");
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

    fn opens(v: &[u8]) -> bool {
        v.first() == Some(&b'"') && (v.len() == 1 || v.last() != Some(&b'"'))
    }

    fn c_quoted(&self, label: &[u8], v: &[u8]) -> Vec<u8> {
        if v.contains(&b'\n') {
            return self.c_block(label, v);
        }
        cat!(b"  ", label, b": \"", v, b"\"\n")
    }

    fn c_xfield(&self, k: &[u8], v: &[u8]) -> Vec<u8> {
        if v.contains(&b'\n') || ((k == b"WHAT" || k == b"OBJECTIVE") && Self::opens(v)) {
            return self.c_block(k, v);
        }
        cat!(b"  ", k, b": ", v, b"\n")
    }

    fn c_xl(&self, p: &[u8]) -> Vec<u8> {
        let mut o = Vec::new();
        let lines = kid(p, b"extra_lines");
        for i in 1..=self.f.nn(&lines) {
            o.extend_from_slice(&self.f.sv(&idx(&lines, i)));
            o.push(b'\n');
        }
        o
    }

    fn c_xf(&self, p: &[u8]) -> Vec<u8> {
        let mut o = Vec::new();
        let fields = kid(p, b"extra_fields");
        for i in 1..=self.f.nn(&fields) {
            let e = idx(&fields, i);
            o.extend_from_slice(
                &self.c_xfield(&self.f.sv(&kid(&e, b"key")), &self.f.sv(&kid(&e, b"value"))),
            );
        }
        o
    }

    fn c_head(&self, w: &[u8], id: &[u8], p: &[u8]) -> Vec<u8> {
        let mut o = cat!(b"@", w, b" ", id);
        if !self.f.nul(&kid(p, b"head_text")) {
            o.push(b' ');
            o.extend_from_slice(&self.f.sv(&kid(p, b"head_text")));
        }
        o.push(b'\n');
        o
    }

    fn c_state(&self, p: &[u8]) -> Vec<u8> {
        let mut o = self.c_xl(p);
        o.extend_from_slice(&cat!(
            b"status: ",
            &self.f.sv(&kid(p, b"status")),
            b"\ncurrent_anchor: ",
            &self.f.sv(&kid(p, b"current_anchor"))
        ));
        o.extend_from_slice(&cat!(
            b"\nobjective: \"",
            &self.f.sv(&kid(p, b"objective")),
            b"\"\nrepos: ["
        ));
        o.extend_from_slice(&self.list_join(&kid(p, b"repos"), b", "));
        o.extend_from_slice(b"]\n");
        if !self.f.nul(&kid(p, b"ref_sessions")) {
            o.extend_from_slice(b"ref_sessions: [");
            o.extend_from_slice(&self.list_join(&kid(p, b"ref_sessions"), b", "));
            o.extend_from_slice(b"]\n");
        }
        for i in 1..=self.f.nn(&kid(p, b"extra_fields")) {
            let e = idx(&kid(p, b"extra_fields"), i);
            o.extend_from_slice(&self.f.sv(&kid(&e, b"key")));
            o.extend_from_slice(b": ");
            o.extend_from_slice(&self.f.sv(&kid(&e, b"value")));
            o.push(b'\n');
        }
        o
    }

    fn c_task(&self, p: &[u8]) -> Vec<u8> {
        let mut o = self.c_head(b"task", &self.f.sv(&kid(p, b"slug")), p);
        o.extend_from_slice(&self.c_xl(p));
        o.extend_from_slice(&cat!(b"  STATUS: ", &self.f.sv(&kid(p, b"status")), b"\n"));
        o.extend_from_slice(&self.c_quoted(b"OBJECTIVE", &self.f.sv(&kid(p, b"objective"))));
        if self.f.nn(&kid(p, b"refs")) > 0 {
            o.extend_from_slice(b"  REFS: [");
            o.extend_from_slice(&self.list_join(&kid(p, b"refs"), b", "));
            o.extend_from_slice(b"]\n");
        }
        if !self.f.nul(&kid(p, b"description")) {
            o.extend_from_slice(&self.c_block(b"DESCRIPTION", &self.f.sv(&kid(p, b"description"))));
        }
        if !self.f.nul(&kid(p, b"criteria")) {
            o.extend_from_slice(
                &self.c_block(b"ACCEPTANCE CRITERIA", &self.f.sv(&kid(p, b"criteria"))),
            );
        }
        if !self.f.nul(&kid(p, b"details")) {
            o.extend_from_slice(
                &self.c_block(b"IMPLEMENTATION DETAILS", &self.f.sv(&kid(p, b"details"))),
            );
        }
        o.extend_from_slice(&self.c_xf(p));
        o
    }

    fn c_closer(&self, p: &[u8]) -> Vec<u8> {
        let mut o = cat!(b"  ", &self.f.sv(&kid(p, b"kind")), b": ");
        o.extend_from_slice(&self.list_join(&kid(p, b"targets"), b" "));
        if !self.f.nul(&kid(p, b"extra_text")) {
            if self.f.nn(&kid(p, b"targets")) > 0 {
                o.push(b' ');
            }
            o.extend_from_slice(&self.f.sv(&kid(p, b"extra_text")));
        }
        if !self.f.nul(&kid(p, b"verdict")) {
            o.extend_from_slice(&cat!(
                b" (",
                &self.f.sv(&kid(p, b"verdict")),
                b": ",
                &self.f.sv(&kid(p, b"reason")),
                b")"
            ));
        } else if !self.f.nul(&kid(p, b"reason")) {
            o.extend_from_slice(&cat!(b" (", &self.f.sv(&kid(p, b"reason")), b")"));
        }
        o
    }

    fn c_entry(&self, p: &[u8]) -> Vec<u8> {
        let mut o = self.c_head(b"entry", &self.f.sv(&kid(p, b"slug")), p);
        o.extend_from_slice(&self.c_xl(p));
        o.extend_from_slice(&self.c_xf(p));
        if !self.f.nul(&kid(p, b"anchor")) {
            o.extend_from_slice(&cat!(b"  ANCHOR: ", &self.f.sv(&kid(p, b"anchor")), b"\n"));
        }
        if !self.f.nul(&kid(p, b"legacy_status")) {
            o.extend_from_slice(&cat!(
                b"  STATUS: ",
                &self.f.sv(&kid(p, b"legacy_status")),
                b"\n"
            ));
        }
        if !self.f.nul(&kid(p, b"what")) {
            o.extend_from_slice(&self.c_quoted(b"WHAT", &self.f.sv(&kid(p, b"what"))));
        }
        if !self.f.nul(&kid(p, b"group")) {
            o.extend_from_slice(&cat!(b"  GROUP: ", &self.f.sv(&kid(p, b"group")), b"\n"));
        }
        if !self.f.nul(&kid(p, b"rhythm")) {
            o.extend_from_slice(&cat!(b"  RHYTHM: ", &self.f.sv(&kid(p, b"rhythm")), b"\n"));
        }
        if !self.f.nul(&kid(p, b"thread")) {
            o.extend_from_slice(&cat!(b"  THREAD: ", &self.f.sv(&kid(p, b"thread")), b"\n"));
        }
        for i in 1..=self.f.nn(&kid(p, b"refs")) {
            o.extend_from_slice(&cat!(
                b"  REF: \"",
                &self.f.sv(&idx(&kid(p, b"refs"), i)),
                b"\"\n"
            ));
        }
        for i in 1..=self.f.nn(&kid(p, b"closers")) {
            o.extend_from_slice(&self.c_closer(&idx(&kid(p, b"closers"), i)));
            o.push(b'\n');
        }
        if self.f.bv(&kid(p, b"knowledge")) {
            o.extend_from_slice(b"  KNOWLEDGE: true\n");
        }
        o
    }

    fn c_anchor(&self, p: &[u8]) -> Vec<u8> {
        if !self.f.nul(&kid(p, b"date")) {
            let mut o = cat!(
                b"@anchor ",
                &self.f.sv(&kid(p, b"anchor")),
                b" ",
                &self.f.sv(&kid(p, b"date")),
                b"\n"
            );
            o.extend_from_slice(&self.c_xl(p));
            return o;
        }
        if !self.f.nul(&kid(p, b"continues")) && !self.f.nul(&kid(p, b"attention")) {
            let mut o = cat!(
                b"@anchor ",
                &self.f.sv(&kid(p, b"anchor")),
                b" (\"continues ",
                &self.f.sv(&kid(p, b"continues")),
                b"\", attention: "
            );
            o.extend_from_slice(&self.f.sv(&kid(p, b"attention")));
            o.extend_from_slice(b")\n");
            o.extend_from_slice(&self.c_xl(p));
            return o;
        }
        self.c_head(b"anchor", &self.f.sv(&kid(p, b"anchor")), p)
    }

    fn c_finding(&self, p: &[u8]) -> Vec<u8> {
        let mut o = self.c_head(b"finding", &self.f.sv(&kid(p, b"name")), p);
        o.extend_from_slice(&self.c_xl(p));
        let sup = kid(p, b"supersedes");
        if !self.f.znull(&sup) && self.f.ex(&kid(&sup, b"name")) {
            o.extend_from_slice(&cat!(
                b"  SUPERSEDES: ",
                &self.f.sv(&kid(&sup, b"name")),
                b" (",
                &self.f.sv(&kid(&sup, b"reason")),
                b")\n"
            ));
        }
        for i in 1..=self.f.nn(&kid(p, b"refs")) {
            o.extend_from_slice(&cat!(
                b"  REF: \"",
                &self.f.sv(&idx(&kid(p, b"refs"), i)),
                b"\"\n"
            ));
        }
        o.extend_from_slice(&self.c_block(b"SUMMARY", &self.f.sv(&kid(p, b"summary"))));
        o.extend_from_slice(&self.c_xf(p));
        o
    }

    fn c_opaque(&self, p: &[u8]) -> Vec<u8> {
        let mut o = self.f.sv(&kid(p, b"head"));
        o.push(b'\n');
        for i in 1..=self.f.nn(&kid(p, b"lines")) {
            o.extend_from_slice(&self.f.sv(&idx(&kid(p, b"lines"), i)));
            o.push(b'\n');
        }
        o
    }

    fn kind(&self, p: &[u8], dflt: &[u8]) -> Vec<u8> {
        if self.f.ex(&kid(p, b"kind")) {
            self.f.sv(&kid(p, b"kind"))
        } else {
            dflt.to_vec()
        }
    }

    fn canon(&self, p: &[u8], k: &[u8]) -> Vec<u8> {
        match k {
            b"task" => self.c_task(p),
            b"finding" => self.c_finding(p),
            b"anchor" => self.c_anchor(p),
            b"entry" => self.c_entry(p),
            b"opaque" => self.c_opaque(p),
            _ => Vec::new(),
        }
    }

    fn span(&self, p: &[u8], k: &[u8]) -> Vec<u8> {
        let mut t = self.canon(p, k);
        if !self.f.nul(&kid(p, b"next")) && self.f.sv(&kid(p, b"next")) != b"anchor" {
            t.push(b'\n');
        }
        t
    }

    fn block(&self, p: &[u8], k: &[u8]) -> Vec<u8> {
        let mut t = self.span(p, k);
        while t.len() >= 2 && &t[t.len() - 2..] == b"\n\n" {
            t.pop();
        }
        t
    }

    // ---- the board ----

    /// The fixed head of a completion receipt's WHAT, `backlog/<task-slug>: DONE`, cut at the
    /// first `: DONE` after the task slug, never by a length; the evidence stays out of the line.
    fn receipt_head(&self, p: &[u8]) -> Vec<u8> {
        let what = self.f.sv(&kid(p, b"what"));
        match what.windows(6).position(|w| w == b": DONE") {
            Some(at) => what[..at + 6].to_vec(),
            None => what,
        }
    }

    fn v_board(&mut self, p: &[u8]) {
        self.v_board_sel(p, None);
    }

    /// The board with the load's picks applied: a live entry the selection marks a receipt loads
    /// as its one line; every other entry loads whole. The footer prints from the selection's
    /// count, as the board (no selection) keeps every entry whole and prints none.
    fn v_board_sel(&mut self, p: &[u8], sel: Option<(&[ctx_core::load::EntryPick], usize)>) {
        let u = self.f.sv(&kid(p, b"unit"));
        let live = self.f.nn(&kid(p, b"live"));
        let tasks = self.f.nn(&kid(p, b"open_tasks"));
        let threads = self.f.nn(&kid(p, b"open_threads"));
        let bp = self.f.bv(&kid(p, b"backlog_present"));
        if !bp {
            self.warn(&cat!(b"WARNING: missing backlog: unit ", &u));
        }
        let usize_units = |n: usize, one: &str, many: &str| {
            if n == 1 {
                one.to_string()
            } else {
                many.to_string()
            }
        };
        let head = if bp {
            format!(
                "board {}: {} live {}, {} open {}",
                text(&u),
                live,
                usize_units(live, "entry", "entries"),
                tasks,
                usize_units(tasks, "task", "tasks")
            )
        } else {
            format!(
                "board {}: {} live {}, no backlog",
                text(&u),
                live,
                usize_units(live, "entry", "entries")
            )
        };
        self.line(head.as_bytes());
        if !self.zp.is_empty() && self.view == b"board" {
            let saved = std::mem::take(&mut self.zp);
            self.line(&cat!(
                b"legend: ~/ stands for ",
                &saved,
                b" (ctx unit get prints the full address)"
            ));
            self.zp = saved;
        }
        if live > 0 {
            self.line(b"");
            for i in 1..=live {
                let ip = idx(&kid(p, b"live"), i);
                let mut text = self.span(&ip, b"entry");
                let short = sel.is_some_and(|(picks, _)| {
                    picks
                        .iter()
                        .any(|e| e.ordinal == i && e.form == ctx_core::load::EntryForm::Receipt)
                });
                if short {
                    let sep: &[u8] = if text.ends_with(b"\n\n") {
                        b"\n\n"
                    } else {
                        b"\n"
                    };
                    text = cat!(
                        b"  [",
                        &self.f.sv(&kid(&ip, b"anchor")),
                        b"] ",
                        &self.f.sv(&kid(&ip, b"slug")),
                        b": ",
                        &self.receipt_head(&ip),
                        sep
                    );
                }
                self.putl(&text);
            }
            if sel.is_some_and(|(_, older)| older > 0) {
                self.line(&cat!(
                    b"  read an older completion receipt whole: ctx unit entry show ",
                    &u,
                    b" <slug>"
                ));
            }
        }
        if tasks > 0 {
            self.line(b"");
            self.line(b"OPEN TASKS");
            for i in 1..=tasks {
                self.line(&cat!(b"  ", &self.f.sv(&idx(&kid(p, b"open_tasks"), i))));
            }
            self.line(b"the entries say what happened; these say what remains");
        }
        if threads > 0 {
            self.line(b"");
            self.line(b"OPEN THREADS (awaiting outside the unit)");
            for i in 1..=threads {
                let e = idx(&kid(p, b"open_threads"), i);
                let l = cat!(
                    b"  ",
                    &self.f.sv(&kid(&e, b"slug")),
                    b" (",
                    &self.f.sv(&kid(&e, b"anchor")),
                    b"): ",
                    &self.f.sv(&kid(&e, b"thread"))
                );
                self.line(&l);
            }
            self.line(b"these await someone outside: resolve or re-ask");
        }
    }

    // ---- the load ----

    /// The one line a finished task loads as: its slug and one-line objective, with the span's
    /// canonical separator. The core's pick says which task; this makes the line.
    fn one_line(&self, p: &[u8], span: &[u8]) -> Vec<u8> {
        let sep: &[u8] = if span.ends_with(b"\n\n") {
            b"\n\n"
        } else {
            b"\n"
        };
        cat!(
            b"  [DONE] ",
            &self.f.sv(&kid(p, b"slug")),
            b": ",
            &self.f.sv(&kid(p, b"objective")),
            sep
        )
    }

    fn done_block(&self, text: &[u8]) -> Vec<u8> {
        let mut b: Vec<&[u8]> = text.split(|&c| c == b'\n').collect();
        if b.last().is_some_and(|l| l.is_empty()) {
            b.pop();
        }
        let n = b.len();
        let mut endc = n;
        while endc >= 1 && b[endc - 1].is_empty() {
            endc -= 1;
        }
        let mut st = Vec::new();
        for l in b.iter().take(endc).skip(1) {
            if l.starts_with(b"  STATUS:") && l.get(9).is_some_and(|&c| c == b' ' || c == b'\t') {
                st = l[9..]
                    .iter()
                    .copied()
                    .skip_while(|&c| c == b' ' || c == b'\t')
                    .collect();
                if let Some(p) = st.iter().position(|&c| c == b' ' || c == b'\t') {
                    st.truncate(p);
                }
                break;
            }
        }
        if st != b"DONE" {
            return text.to_vec();
        }
        let mut o = Vec::new();
        let mut firststat = false;
        let mut mode = "";
        for (i, ln) in b.iter().take(endc).enumerate() {
            if i == 0 {
                o.extend_from_slice(&cat!(ln, b"\n"));
                continue;
            }
            if ln.starts_with(b"  STATUS:") && ln.get(9).is_some_and(|&c| c == b' ' || c == b'\t') {
                if !firststat {
                    firststat = true;
                    o.extend_from_slice(&cat!(ln, b"\n"));
                }
                mode = "";
                continue;
            }
            if ln.starts_with(b"  OBJECTIVE:") {
                o.extend_from_slice(&cat!(ln, b"\n"));
                mode = "obj";
                continue;
            }
            if ln.starts_with(b"  DESCRIPTION") {
                let rest = &ln[13..];
                let t = rest
                    .iter()
                    .take_while(|&&c| c == b' ' || c == b'\t')
                    .count();
                if rest[t..].starts_with(b"::") {
                    o.extend_from_slice(&cat!(ln, b"\n"));
                    mode = "desc";
                    continue;
                }
            }
            if ln.starts_with(b"  ") && ln.get(2).is_some_and(u8::is_ascii_uppercase) {
                mode = "";
                continue;
            }
            if mode == "obj" || mode == "desc" {
                o.extend_from_slice(&cat!(ln, b"\n"));
            }
        }
        for l in b.iter().skip(endc) {
            o.extend_from_slice(&cat!(l, b"\n"));
        }
        o
    }

    fn load_backlog(&mut self, p: &[u8], u: &[u8], sel: Option<&ctx_core::load::Selection>) {
        if self.f.nul(&kid(p, b"preamble")) {
            self.warn(&cat!(b"WARNING: missing backlog: unit ", u));
            self.line(b"(no backlog yet)");
            return;
        }
        let mut any = false;
        let t = self.f.sv(&kid(p, b"preamble"));
        if !t.is_empty() {
            self.putl(&t);
            any = true;
        }
        for i in 1..=self.f.nn(&kid(p, b"tasks")) {
            let ip = idx(&kid(p, b"tasks"), i);
            let k = self.kind(&ip, b"task");
            let mut t = self.span(&ip, &k);
            if k == b"task" {
                let form = sel
                    .and_then(|s| s.tasks.iter().find(|p| p.ordinal == i))
                    .map(|p| p.form);
                t = match form {
                    Some(ctx_core::load::TaskForm::OneLine) => self.one_line(&ip, &t),
                    Some(ctx_core::load::TaskForm::Compact) => self.done_block(&t),
                    _ => t,
                };
            }
            if !t.is_empty() {
                self.putl(&t);
                any = true;
            }
        }
        if sel.is_some_and(|s| s.counts.done > 0) {
            self.line(&cat!(
                b"  read a finished task whole: ctx unit task show ",
                u,
                b" <slug>"
            ));
        }
        if !any {
            self.line(b"(empty backlog)");
        }
    }

    fn load_knowledge(
        &mut self,
        p: &[u8],
        u: &[u8],
        sel: Option<(&[ctx_core::load::FindingPick], usize)>,
    ) {
        if self.f.znull(p) || self.f.nul(&kid(p, b"preamble")) {
            self.warn(&cat!(b"WARNING: missing knowledge: unit ", u));
            self.line(b"(no knowledge yet)");
            return;
        }
        let mut any = false;
        let t = self.f.sv(&kid(p, b"preamble"));
        if !t.is_empty() {
            self.putl(&t);
            any = true;
        }
        for i in 1..=self.f.nn(&kid(p, b"findings")) {
            let ip = idx(&kid(p, b"findings"), i);
            let kind = self.kind(&ip, b"finding");
            // an opaque item carries no pick and is never a finding left out
            if kind == b"finding"
                && sel.is_some_and(|(picks, _)| {
                    picks
                        .iter()
                        .any(|f| f.ordinal == i && f.form == ctx_core::load::FindingForm::LeftOut)
                })
            {
                continue;
            }
            let t = self.span(&ip, &kind);
            if !t.is_empty() {
                self.putl(&t);
                any = true;
            }
        }
        if sel.is_some_and(|(_, left_out)| left_out > 0) {
            self.line(&cat!(
                b"  read a superseded finding whole: ctx unit finding show ",
                u,
                b" <NAME>"
            ));
        } else if !any {
            self.line(b"(empty knowledge)");
        }
    }

    fn load_ref(&mut self, p: &[u8], sel: Option<&ctx_core::load::RefPick>) {
        let u = self.f.sv(&kid(p, b"unit"));
        self.sec = cat!(b"ref ", &u);
        self.line(&cat!(b"# === REF UNIT: ", &u, b" (READ-ONLY) ==="));
        self.line(
            b"# NOTICE: Read-only reference context. Do not edit, resolve, or append entries here.",
        );
        self.line(b"# All new tasks, active events, and state changes belong exclusively to the active unit.");
        self.line(b"# --- ref knowledge ---");
        let k = kid(p, b"knowledge");
        self.load_knowledge(
            &k,
            &u,
            sel.map(|r| (r.findings.as_slice(), r.counts.left_out)),
        );
        self.line(b"# --- ref live journal ---");
        let b = kid(p, b"board");
        if self.f.znull(&b) || !self.f.ex(&kid(&b, b"unit")) {
            self.warn(&cat!(b"WARNING: missing journal: unit ", &u));
            self.line(b"(no journal yet)");
        } else {
            self.v_board_sel(&b, sel.map(|r| (r.entries.as_slice(), r.counts.older)));
        }
    }

    fn v_load(&mut self) {
        self.tagged = true;
        let u = self.f.sv(b"unit");
        let sel = self.inp.selection.as_ref();
        self.sec = b"state".to_vec();
        let st = self.c_state(b"state");
        self.putl(&st);
        self.sec = b"backlog".to_vec();
        self.load_backlog(b"backlog", &u, sel);
        self.sec = b"knowledge".to_vec();
        self.load_knowledge(
            b"knowledge",
            &u,
            sel.map(|s| (s.findings.as_slice(), s.counts.left_out)),
        );
        self.sec = b"journal".to_vec();
        if self.f.znull(b"board") || !self.f.ex(b"board.unit") {
            self.warn(&cat!(b"WARNING: missing journal: unit ", &u));
            self.line(b"(no journal yet)");
        } else {
            self.v_board_sel(
                b"board",
                sel.map(|s| (s.entries.as_slice(), s.counts.older)),
            );
        }
        for i in 1..=self.f.nn(b"refs") {
            let rp = sel.and_then(|s| s.refs.get(i - 1));
            self.load_ref(&idx(b"refs", i), rp);
        }
    }

    fn v_refload(&mut self) {
        self.tagged = true;
        let sel = self.inp.selection.as_ref();
        for i in 1..=self.f.nn(b"refs") {
            let rp = sel.and_then(|s| s.refs.get(i - 1));
            self.load_ref(&idx(b"refs", i), rp);
        }
    }

    // ---- the audit ----

    fn audit_line(&self, p: &[u8]) -> Vec<u8> {
        let code = self.f.sv(&kid(p, b"code"));
        let slug = self.f.sv(&kid(p, b"slug"));
        let detail = self.f.sv(&kid(p, b"detail"));
        let ln = if self.f.nul(&kid(p, b"line")) {
            Vec::new()
        } else {
            cat!(b" at line ", &self.f.num(&kid(p, b"line")))
        };
        match code.as_slice() {
            b"LEGACY_DUPLICATE_SLUG" => {
                if self.f.nul(&kid(p, b"line")) {
                    return cat!(
                        b"LEGACY DUPLICATE SLUG: ",
                        &slug,
                        b" (occurrence ",
                        &self.f.num(&kid(p, b"occurrence")),
                        b"; warning: a closer closes the occurrences before it)"
                    );
                }
                cat!(
                    b"LEGACY DUPLICATE SLUG",
                    &ln,
                    b": ",
                    &slug,
                    b" (first at line ",
                    &self.f.num(&kid(p, b"first_line")),
                    b"; warning: a closer closes the occurrences before it)"
                )
            }
            b"DATELESS_SLUG" => cat!(b"DATELESS SLUG", &ln, b": ", &slug),
            b"INLINE_MARKER" => cat!(b"INLINE MARKER", &ln, b": ", &slug),
            b"BRACKETED_FIELD" => cat!(b"BRACKETED FIELD", &ln, b": ", &detail),
            b"SLUGLESS_CLOSER" => cat!(b"SLUGLESS CLOSER", &ln, b": no valid date-slug target"),
            b"DANGLING_CLOSER" => {
                if self.f.nul(&kid(p, b"line")) {
                    cat!(b"DANGLING CLOSER: ", &detail, b" (in ", &slug, b")")
                } else {
                    cat!(b"DANGLING CLOSER", &ln, b": ", &detail)
                }
            }
            b"UNHARVESTED_KNOWLEDGE" => cat!(b"UNHARVESTED KNOWLEDGE", &ln, b": ", &slug),
            b"DONE_WITHOUT_EVENT" => {
                cat!(b"DONE WITHOUT EVENT (backlog/", &slug, b": DONE): ", &slug)
            }
            b"MISSING_THREAD" => cat!(
                b"MISSING THREAD",
                &ln,
                b": ",
                &slug,
                b" (declare THREAD: <what it awaits> | none)"
            ),
            _ => cat!(&code, &ln, b": ", &slug),
        }
    }

    fn v_audit(&mut self) {
        for i in 1..=self.f.nn(b"findings") {
            let l = self.audit_line(&idx(b"findings", i));
            self.line(&l);
        }
        if !self.f.bv(b"clean") {
            self.rc = 1;
            return;
        }
        let n = self.f.nn(b"open_threads");
        if n == 0 {
            self.line(b"open threads: none");
            return;
        }
        self.line(b"OPEN THREADS (awaiting resolution):");
        for i in 1..=n {
            let e = idx(b"open_threads", i);
            let mut l: Vec<u8> = if self.f.nul(&kid(&e, b"line")) {
                b"  ".to_vec()
            } else {
                cat!(b"  line ", &self.f.num(&kid(&e, b"line")), b": ")
            };
            l.extend_from_slice(&cat!(
                &self.f.sv(&kid(&e, b"slug")),
                b" (",
                &self.f.sv(&kid(&e, b"thread")),
                b")"
            ));
            self.line(&l);
        }
    }

    // ---- the close ----

    fn v_close(&mut self) {
        let u = self.f.sv(b"unit");
        if !self.f.bv(b"audit.clean") {
            let n = self.f.nn(&kid(b"audit", b"findings"));
            if n == 0 {
                self.warn(&cat!(
                    b"WARNING: audit failed rc=1 (run: ctx unit audit ",
                    &u,
                    b")"
                ));
            }
            for i in 1..=n {
                let l = self.audit_line(&idx(&kid(b"audit", b"findings"), i));
                self.warn(&cat!(b"WARNING: ", &l));
            }
        }
        if self.f.nn(b"open_tasks") > 0 {
            let l = self.list_join(b"open_tasks", b", ");
            self.warn(&cat!(b"WARNING: open tasks: ", &l));
        }
        self.line(&cat!(b"CLOSED: ", &u));
    }

    // ---- the listings ----
    fn list_keeps(&self, p: &[u8]) -> bool {
        if !self.inp.has_repo {
            return true;
        }
        for i in 1..=self.f.nn(&kid(p, b"repos")) {
            if self.f.sv(&idx(&kid(p, b"repos"), i)) == self.inp.repo {
                return true;
            }
        }
        false
    }

    fn list_miss(&mut self) -> Result<(), Refusal> {
        if !self.inp.has_repo {
            return Ok(());
        }
        let n = self.f.nn(b"units");
        for i in 1..=n {
            if self.list_keeps(&idx(b"units", i)) {
                return Ok(());
            }
        }
        let mut known = BTreeSet::new();
        for i in 1..=n {
            let repos = kid(&idx(b"units", i), b"repos");
            for j in 1..=self.f.nn(&repos) {
                known.insert(self.f.sv(&idx(&repos, j)));
            }
        }
        let mut list = Vec::new();
        for (i, k) in known.iter().enumerate() {
            if i > 0 {
                list.extend_from_slice(b", ");
            }
            list.extend_from_slice(k);
        }
        Err(self.fail(&cat!(
            b"ERROR: no unit touches repo: ",
            &self.inp.repo,
            b" (known: ",
            &list,
            b")"
        )))
    }

    /// The state group rule over a rendered state: the status word, the current_anchor line,
    /// and every objective line in order.
    fn state_of(&self, p: &[u8]) -> (Vec<u8>, Vec<u8>, Vec<Vec<u8>>) {
        let st = self.c_state(p);
        let mut status = Vec::new();
        let mut anchor = Vec::new();
        let mut obj: Vec<Vec<u8>> = Vec::new();
        let mut cur = "";
        for ln in split_text(&st) {
            if trimmed(&ln).is_empty() {
                cur = "";
                continue;
            }
            if ln.first().is_some_and(|&c| c == b' ' || c == b'\t') {
                if cur == "objective" {
                    obj.push(ln);
                }
                continue;
            }
            if ln.starts_with(b"status:") {
                status = trimmed(&ln[7..]).to_vec();
                cur = "status";
            } else if ln.starts_with(b"current_anchor:") {
                anchor = ln;
                cur = "current_anchor";
            } else if ln.starts_with(b"objective:") {
                obj = vec![ln];
                cur = "objective";
            } else if ln.starts_with(b"repos:") {
                cur = "repos";
            } else {
                cur = "";
            }
        }
        (status, anchor, obj)
    }

    fn active_next(&self, p: &[u8]) -> Vec<u8> {
        let nt = !self.f.nul(&kid(p, b"next_task.slug"));
        let bp = self.f.bv(&kid(p, b"backlog_present"));
        let tc: usize = String::from_utf8_lossy(&self.f.num(&kid(p, b"task_count")))
            .parse()
            .unwrap_or(0);
        let s: Vec<u8> = if !bp {
            b"none (no backlog)".to_vec()
        } else if tc == 0 {
            b"none (empty backlog)".to_vec()
        } else if !nt {
            b"none (no open task)".to_vec()
        } else {
            cat!(
                &self.f.sv(&kid(p, b"next_task.slug")),
                b" (",
                &self.f.sv(&kid(p, b"next_task.status")),
                b")"
            )
        };
        cat!(b"next: ", &s)
    }

    /// A record-shaped unit's next move as the list prints it: its chain, or the no-work words.
    fn record_next(&self, p: &[u8]) -> Vec<u8> {
        if self.f.nul(&kid(p, b"next_move")) {
            b"no open scope".to_vec()
        } else {
            self.f.sv(&kid(p, b"next_move"))
        }
    }

    fn v_active(&mut self) {
        let n = self.f.nn(b"units");
        if n == 0 && self.f.sv(b"store") == b"absent" {
            self.line(b"no units yet");
            return;
        }
        if let Err(f) = self.list_miss() {
            self.err = f.stderr;
            self.rc = f.rc;
            return;
        }
        if self.f.bv(b"record") {
            self.v_active_record(n);
            return;
        }
        let mut nact = 0;
        let mut ntot = 0;
        for k in 1..=n {
            let p = idx(b"units", k);
            if !self.list_keeps(&p) {
                continue;
            }
            ntot += 1;
            let (status, anchor, objective) = self.state_of(&p);
            if status == b"ACTIVE" {
                if nact > 0 {
                    self.line(b"");
                }
                nact += 1;
                let slug = self.f.sv(&kid(&p, b"unit"));
                self.line(&slug);
                if !anchor.is_empty() {
                    self.line(&cat!(b"  ", &anchor));
                }
                if !self.f.bv(&kid(&p, b"backlog_present")) {
                    self.warn(&cat!(b"WARNING: missing backlog: unit ", &slug));
                }
                let next = self.active_next(&p);
                self.line(&cat!(b"  ", &next));
                for l in objective {
                    self.line(&cat!(b"  ", &l));
                }
            } else if status != b"CLOSED" {
                self.warn(&cat!(
                    b"WARNING: unrecognized status [",
                    &status,
                    b"] in state: unit ",
                    &self.f.sv(&kid(&p, b"unit"))
                ));
            }
        }
        if nact == 0 {
            self.line(b"no active units");
        }
        let count = format!("closed: {}", ntot - nact);
        self.line(count.as_bytes());
    }

    fn v_active_record(&mut self, n: usize) {
        let mut nact = 0;
        let mut ntot = 0;
        for k in 1..=n {
            let p = idx(b"units", k);
            if !self.list_keeps(&p) {
                continue;
            }
            ntot += 1;
            let status = self.f.sv(&kid(&p, b"status"));
            let slug = self.f.sv(&kid(&p, b"unit"));
            if status == b"active" {
                if nact > 0 {
                    self.line(b"");
                }
                nact += 1;
                self.line(&slug);
                self.line(&cat!(b"  status: ", &status));
                self.line(&cat!(b"  next: ", &self.record_next(&p)));
                self.line(&cat!(b"  objective: ", &self.f.sv(&kid(&p, b"objective"))));
            } else if status != b"closed" {
                self.warn(&cat!(
                    b"WARNING: unrecognized status [",
                    &status,
                    b"] in record: unit ",
                    &slug
                ));
            }
        }
        if nact == 0 {
            self.line(b"no active units");
        }
        let count = format!("closed: {}", ntot - nact);
        self.line(count.as_bytes());
    }

    fn v_list_all(&mut self) {
        let n = self.f.nn(b"units");
        if n == 0 && self.f.sv(b"store") == b"absent" {
            self.line(b"no units yet");
            return;
        }
        if let Err(f) = self.list_miss() {
            self.err = f.stderr;
            self.rc = f.rc;
            return;
        }
        if self.f.bv(b"record") {
            for i in 1..=n {
                let p = idx(b"units", i);
                if !self.list_keeps(&p) {
                    continue;
                }
                let l = cat!(
                    &self.f.sv(&kid(&p, b"unit")),
                    b" [",
                    &self.f.sv(&kid(&p, b"status")),
                    b"] ",
                    &self.record_next(&p)
                );
                self.line(&l);
            }
            return;
        }
        for i in 1..=n {
            let p = idx(b"units", i);
            if !self.list_keeps(&p) {
                continue;
            }
            let (status, anchor, _) = self.state_of(&p);
            let mut l = cat!(&self.f.sv(&kid(&p, b"unit")), b" [", &status, b"]");
            if !anchor.is_empty() {
                l.push(b' ');
                l.extend_from_slice(trimmed(
                    &anchor[anchor
                        .iter()
                        .position(|&c| c == b':')
                        .map(|c| c + 1)
                        .unwrap_or(0)..],
                ));
            }
            self.line(&l);
        }
    }

    fn v_refs_to(&mut self) {
        let n = self.f.nn(b"referrers");
        let m = self.f.nn(b"rows");
        if n + m == 0 {
            let f = self.fail(&cat!(b"ERROR: no unit references ", &self.f.sv(b"unit")));
            self.err = f.stderr;
            self.rc = f.rc;
            return;
        }
        let head = format!(
            "refs-to {}: {} {}",
            text(&self.f.sv(b"unit")),
            n + m,
            if n + m == 1 { "referrer" } else { "referrers" }
        );
        self.line(head.as_bytes());
        self.line(b"");
        for i in 1..=n {
            let u = self.f.sv(&idx(b"referrers", i));
            self.line(&cat!(b"  ", &u, b" session ", &u, b" ref_sessions"));
        }
        for i in 1..=m {
            let p = idx(b"rows", i);
            self.line(&cat!(
                b"  ",
                &self.f.sv(&kid(&p, b"unit")),
                b" ",
                &self.f.sv(&kid(&p, b"kind")),
                b" ",
                &self.f.sv(&kid(&p, b"id")),
                b" ",
                &self.f.sv(&kid(&p, b"ref"))
            ));
        }
    }

    /// The transfer's plan, its census, its outside rows, and a dry run's closing line.
    fn v_transfer(&mut self) {
        let s = self.f.sv(b"source");
        let t = self.f.sv(b"target");
        let ntk = self.f.nn(b"tasks");
        let nfd = self.f.nn(b"findings");
        let nen = self.f.nn(b"entries");
        let m = self.f.nn(b"outside");
        self.line(&cat!(b"transfer plan: from ", &s, b" to ", &t));
        for i in 1..=ntk {
            let w = self.f.sv(&idx(b"tasks", i));
            self.line(&cat!(b"  task ", &w, b" to unit#", &t, b"/task/", &w));
        }
        for i in 1..=nfd {
            let w = self.f.sv(&idx(b"findings", i));
            self.line(&cat!(b"  finding ", &w, b" to unit#", &t, b"/finding/", &w));
        }
        for i in 1..=nen {
            let w = self.f.sv(&idx(b"entries", i));
            self.line(&cat!(
                b"  entry ",
                &w,
                b" copied to unit#",
                &t,
                b"/entry/",
                &w
            ));
        }
        self.line(&cat!(
            b"  pointer unit#",
            &s,
            b"/entry/",
            &self.f.sv(b"pointer")
        ));
        let fwd: i64 = String::from_utf8_lossy(&self.f.num(b"forwarded"))
            .parse()
            .unwrap_or(0);
        self.line(&cat!(
            b"  refs forwarded in place: ",
            fwd.to_string().as_bytes()
        ));
        let c = cat!(
            ntk.to_string().as_bytes(),
            b" tasks, ",
            nfd.to_string().as_bytes(),
            b" findings, ",
            nen.to_string().as_bytes(),
            b" entries from ",
            &s,
            b" to ",
            &t
        );
        if !self.f.bv(b"dry_run") {
            self.line(&cat!(b"transferred: ", &c));
        }
        if m == 0 {
            self.line(b"outside referrers: none");
        } else {
            self.line(&cat!(
                b"outside referrers, listed and never rewritten: ",
                m.to_string().as_bytes()
            ));
            for i in 1..=m {
                let p = idx(b"outside", i);
                self.line(&cat!(
                    b"  ",
                    &self.f.sv(&kid(&p, b"unit")),
                    b" ",
                    &self.f.sv(&kid(&p, b"kind")),
                    b" ",
                    &self.f.sv(&kid(&p, b"id")),
                    b" ",
                    &self.f.sv(&kid(&p, b"ref"))
                ));
            }
        }
        if self.f.bv(b"dry_run") {
            self.line(&cat!(b"dry run: would transfer ", &c, b"; nothing written"));
        }
    }

    /// The capability descriptor as the diagnose text prints it; the mode names arrive from the
    /// resolver's registry.
    fn v_diagnose(&mut self) {
        let m = self.inp.modes.clone();
        let s = {
            let n = self.f.nn(b"store");
            let mut o = Vec::new();
            for i in 1..=n {
                let v = self.f.sv(&idx(b"store", i));
                if i > 1 {
                    o.extend_from_slice(b", ");
                }
                o.extend_from_slice(&v);
            }
            o
        };
        self.out.extend_from_slice(&cat!(
            b"  contract:        ",
            &self.f.sv(b"contract"),
            b" (",
            &self.f.sv(b"driver"),
            b" ",
            &self.f.sv(b"version"),
            b")\n"
        ));
        let n = self.f.nn(b"functions");
        self.out.extend_from_slice(&cat!(
            b"  functions:       ",
            n.to_string().as_bytes(),
            b" declared\n"
        ));
        let ns = self.f.nn(b"store");
        self.out.extend_from_slice(&cat!(
            b"  store:           ",
            ns.to_string().as_bytes(),
            b" declared (",
            if s.is_empty() { &b"none"[..] } else { &s },
            b")\n"
        ));
        self.out.extend_from_slice(&cat!(
            b"  search modes:    ",
            if m.is_empty() { &b"none"[..] } else { &m },
            b"\n"
        ));
        let opt = {
            let n = self.f.nn(b"optional");
            let mut o = Vec::new();
            for i in 1..=n {
                let v = self.f.sv(&idx(b"optional", i));
                if i > 1 {
                    o.extend_from_slice(b", ");
                }
                o.extend_from_slice(&v);
            }
            o
        };
        self.out.extend_from_slice(&cat!(
            b"  optional:        ",
            if opt.is_empty() { &b"none"[..] } else { &opt },
            b"\n"
        ));
    }

    /// storage.health's answer as one tab separated line.
    fn v_health(&mut self) {
        self.out.extend_from_slice(&cat!(
            &self.f.sv(b"health"),
            b"\t",
            &self.f.sv(b"detail"),
            b"\t",
            &self.f.sv(b"store"),
            b"\n"
        ));
    }

    fn v_closure(&mut self) {
        let n = self.f.nn(b"closers");
        let slug = self.f.sv(b"slug");
        let u = self.f.sv(b"unit");
        if !self.f.bv(b"closed") {
            self.line(&cat!(b"closure ", &u, b" ", &slug, b": open"));
        } else {
            let v = if self.f.nul(b"closers.1.closer.verdict") {
                Vec::new()
            } else {
                self.f.sv(b"closers.1.closer.verdict")
            };
            if !v.is_empty() {
                self.line(&cat!(b"closure ", &u, b" ", &slug, b": closed (", &v, b")"));
            } else {
                self.line(&cat!(b"closure ", &u, b" ", &slug, b": closed"));
            }
        }
        for i in 1..=n {
            let p = idx(b"closers", i);
            self.line(b"");
            self.line(&cat!(
                b"closer ",
                &self.f.sv(&kid(&p, b"by")),
                b" (",
                &self.f.sv(&kid(&p, b"by_anchor")),
                b")"
            ));
            let c = self.c_closer(&kid(&p, b"closer"));
            self.line(&c);
        }
    }

    fn v_task_list(&mut self) {
        for i in 1..=self.f.nn(b"tasks") {
            let p = idx(b"tasks", i);
            self.out.extend_from_slice(&cat!(
                b"  [",
                &self.f.sv(&kid(&p, b"status")),
                b"] ",
                &self.f.sv(&kid(&p, b"slug")),
                b": ",
                &self.f.sv(&kid(&p, b"objective")),
                b"\n"
            ));
        }
    }

    fn v_entry_list(&mut self) {
        for i in 1..=self.f.nn(b"entries") {
            let p = idx(b"entries", i);
            self.out.extend_from_slice(&cat!(
                b"  [",
                &self.f.sv(&kid(&p, b"anchor")),
                b"] ",
                &self.f.sv(&kid(&p, b"slug")),
                b": ",
                &self.f.sv(&kid(&p, b"what")),
                b"\n"
            ));
        }
    }

    fn v_finding_list(&mut self) {
        for i in 1..=self.f.nn(b"findings") {
            let p = idx(b"findings", i);
            self.out.extend_from_slice(&cat!(
                b"  ",
                &self.f.sv(&kid(&p, b"name")),
                b": ",
                &oneline(&self.f.sv(&kid(&p, b"summary"))),
                b"\n"
            ));
        }
    }

    fn v_finding_show(&mut self) {
        let mut t = self.block(b"finding", b"finding");
        if !self.f.nul(b"finding.superseded_by") {
            let line = cat!(
                b"  SUPERSEDED_BY: ",
                &self.f.sv(b"finding.superseded_by"),
                b"\n"
            );
            match t.iter().position(|&c| c == b'\n') {
                Some(nl) => {
                    let mut o = t[..=nl].to_vec();
                    o.extend_from_slice(&line);
                    o.extend_from_slice(&t[nl + 1..]);
                    t = o;
                }
                None => {
                    t.push(b'\n');
                    t.extend_from_slice(&line);
                }
            }
        }
        self.put(&t);
    }

    fn v_search(&mut self) {
        let n = self.f.nn(b"rows");
        let total_n: i64 = String::from_utf8_lossy(&self.f.num(b"total"))
            .parse()
            .unwrap_or(0);
        let mut l = cat!(
            b"search \"",
            &self.inp.query,
            b"\": ",
            total_n.to_string().as_bytes(),
            b" match",
            if total_n == 1 { b"" } else { b"es" }
        );
        if total_n > 0 {
            l.extend_from_slice(format!(", {} shown", n).as_bytes());
        }
        if self.f.sv(b"mode") != b"exact" {
            l.extend_from_slice(&cat!(b" (mode ", &self.f.sv(b"mode"), b")"));
        }
        l.push(b'\n');
        self.out.extend_from_slice(&l);
        for i in 1..=n {
            let p = idx(b"rows", i);
            let w = if self.f.nul(&kid(&p, b"address")) {
                self.f.sv(&kid(&p, b"container"))
            } else {
                self.f.sv(&kid(&p, b"address"))
            };
            let mut l = cat!(b"  ", &self.f.sv(&kid(&p, b"type")), b" ", &w);
            if !self.f.nul(&kid(&p, b"label")) {
                l.extend_from_slice(&cat!(b" [", &self.f.sv(&kid(&p, b"label")), b"]"));
            }
            l.extend_from_slice(&cat!(
                b": ",
                &oneline_nl(&self.f.sv(&kid(&p, b"snippet"))),
                b"\n"
            ));
            self.out.extend_from_slice(&l);
        }
        if n > 0 {
            self.out
                .extend_from_slice(b"read one: ctx unit get <path> (the address after unit#)\n");
        }
    }

    fn v_resolve(&mut self) -> Result<(), Refusal> {
        let k = self.inp.kind.clone();
        let miss = if self.inp.miss.is_empty() {
            cat!(
                b"resolve: error: reference '",
                &self.inp.claim,
                b"' not found in unit '",
                &self.inp.unit,
                b"' (ERR_ENTITY_NOT_FOUND)"
            )
        } else {
            self.inp.miss.clone()
        };
        for kind in [b"task".as_slice(), b"finding", b"entry"] {
            if k == kind {
                let t = self.span(kind, kind);
                self.put(&t);
                return Ok(());
            }
        }
        let claim = self.inp.claim.clone();
        if k == b"lentry" {
            let mut found = 0;
            for i in 1..=self.f.nn(b"items") {
                let p = idx(b"items", i);
                if self.kind(&p, b"entry") == b"entry" && self.f.sv(&kid(&p, b"slug")) == claim {
                    found = i;
                }
            }
            if found == 0 {
                return Err(self.fail(&miss));
            }
            let t = self.span(&idx(b"items", found), b"entry");
            self.put(&t);
            return Ok(());
        }
        let content = self.f.sv(b"content");
        let mut lines: Vec<&[u8]> = if content.is_empty() {
            Vec::new()
        } else {
            content.split(|&c| c == b'\n').collect()
        };
        if lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop();
        }
        let n = lines.len();
        let mut found = 0;
        let mut keyed = false;
        let at = cat!(b"@", &claim);
        for (i, raw) in lines.iter().enumerate() {
            let mut t = *raw;
            while t
                .last()
                .is_some_and(|&c| c == b' ' || c == b'\t' || c == b'\r')
            {
                t = &t[..t.len() - 1];
            }
            if t == at.as_slice() {
                found = i + 1;
                keyed = false;
            } else if ctx_core::lanes::section_head(t) == Some(claim.as_slice()) {
                // the head rule the report check holds a written report to, so a section the
                // check passes is read at its address
                found = i + 1;
                keyed = true;
            } else if raw.starts_with(b"@claim")
                && raw.get(6).is_some_and(|&c| c == b' ' || c == b'\t')
            {
                let words: Vec<&[u8]> = raw
                    .split(|&c| c == b' ' || c == b'\t')
                    .filter(|w| !w.is_empty())
                    .collect();
                if words.get(1).is_some_and(|w| *w == claim.as_slice()) {
                    found = i + 1;
                    keyed = false;
                }
            }
        }
        if found == 0 {
            return Err(self.fail(&miss));
        }
        let mut e = found + 1;
        if keyed {
            while e <= n
                && !lines[e - 1]
                    .first()
                    .is_some_and(|&c| c != b' ' && c != b'\t' && c != b'\r')
            {
                e += 1;
            }
        } else {
            while e <= n
                && !(lines[e - 1].first() == Some(&b'@')
                    && lines[e - 1].get(1).is_some_and(u8::is_ascii_alphabetic))
            {
                e += 1;
            }
        }
        e -= 1;
        let mut o = Vec::new();
        for l in lines.iter().take(e).skip(found - 1) {
            o.extend_from_slice(&cat!(l, b"\n"));
        }
        self.put(&o);
        Ok(())
    }

    fn v_lane_doc(&mut self) {
        if self.f.nul(b"content") {
            self.out.push(b'\n');
            return;
        }
        let mut v = self.f.num(b"content");
        while v.len() >= 2 && &v[v.len() - 2..] == b"\\n" && !odd_bs_before(&v, v.len() - 2) {
            v.truncate(v.len() - 2);
        }
        let text = unesc(&v);
        self.out.extend_from_slice(&text);
        self.out.push(b'\n');
    }

    fn v_lane_journal(&mut self) {
        let mut o = self.f.sv(b"preamble");
        for i in 1..=self.f.nn(b"items") {
            let p = idx(b"items", i);
            o.extend_from_slice(&self.span(&p, &self.kind(&p, b"entry")));
        }
        while o.last() == Some(&b'\n') {
            o.pop();
        }
        o.push(b'\n');
        self.put(&o);
    }
}

fn text(b: &[u8]) -> &str {
    std::str::from_utf8(b).unwrap_or_default()
}

fn split_text(t: &[u8]) -> Vec<Vec<u8>> {
    if t.is_empty() {
        return Vec::new();
    }
    t.split(|&c| c == b'\n').map(|l| l.to_vec()).collect()
}

fn trimmed(l: &[u8]) -> &[u8] {
    let start = l
        .iter()
        .position(|&c| c != b' ' && c != b'\t')
        .unwrap_or(l.len());
    let end = l
        .iter()
        .rposition(|&c| c != b' ' && c != b'\t')
        .map(|i| i + 1)
        .unwrap_or(start);
    &l[start..end.max(start)]
}

fn oneline(v: &[u8]) -> Vec<u8> {
    v.iter()
        .map(|&c| if c == b'\n' || c == b'\t' { b' ' } else { c })
        .collect()
}

fn oneline_nl(v: &[u8]) -> Vec<u8> {
    v.iter()
        .map(|&c| if c == b'\n' { b' ' } else { c })
        .collect()
}

fn odd_bs_before(v: &[u8], pos: usize) -> bool {
    let mut n = 0;
    while pos > n && v[pos - 1 - n] == b'\\' {
        n += 1;
    }
    n % 2 == 1
}

// ---- the storage probe and sweep text forms (the storage library's one text reader) ----

/// The leftover kinds and their text names, in the answers' fixed order.
const KINDS: &[(&[u8], &[u8])] = &[
    (b"stray_files", b"stray files"),
    (b"nonkey_folders", b"folders outside the key shape"),
    (b"empty_folders", b"empty folders"),
    (b"links", b"symbolic links"),
    (b"special_files", b"special files"),
    (b"unreadable_folders", b"unreadable folders"),
    (b"remnants", b"lock or write remnants"),
    (b"shadowed_keys", b"keys the root shadows"),
    (b"outside_keys", b"keys outside the document rules"),
    (b"refused_keys", b"keys the key rule refuses"),
    (b"newline_names", b"names holding a newline"),
    (b"record_leftovers", b"records of no declared container"),
    (
        b"declared_strays",
        b"stray files under a declared container",
    ),
];

fn count(v: &[u8]) -> i64 {
    String::from_utf8_lossy(v)
        .trim()
        .parse::<f64>()
        .map(|n| n.round() as i64)
        .unwrap_or(0)
}

fn plural(n: i64, one: &str, many: &str) -> String {
    format!("{} {}", n, if n == 1 { one } else { many })
}

fn leaving(n: i64) -> String {
    format!(
        "leaving {} untouched ({} rights need fixing)",
        plural(n, "unreadable folder", "unreadable folders"),
        if n == 1 { "its" } else { "their" }
    )
}

fn root_state(f: &Flat, r: &[u8]) -> Vec<u8> {
    f.sv(&kid(r, b"state"))
}

/// The items and bytes one probe's flat answer holds beyond its records, summed over its walked
/// roots; None when neither root was walked.
pub fn leftovers_items(flat: &[u8]) -> Option<(i64, i64)> {
    let f = Flat::new(flat);
    let mut walked = false;
    let (mut items, mut bytes) = (0i64, 0i64);
    for r in [&b"root"[..], &b"fallback"[..]] {
        if root_state(&f, r) != b"walked" {
            continue;
        }
        walked = true;
        for (k, _) in KINDS {
            items += count(&f.num(&cat!(&kid(&kid(r, b"kinds"), k), b".count")));
            bytes += count(&f.num(&cat!(&kid(&kid(r, b"kinds"), k), b".bytes")));
        }
    }
    walked.then_some((items, bytes))
}

/// store_leftovers_text summary: one line per root with its records, entries, and every kind
/// found beyond the records.
pub fn leftovers_summary(flat: &[u8]) -> Vec<u8> {
    let f = Flat::new(flat);
    let mut out = Vec::new();
    for (r, label) in [
        (&b"root"[..], &b"root"[..]),
        (&b"fallback"[..], &b"fallback root"[..]),
    ] {
        let st = root_state(&f, r);
        if st == b"walked" {
            let mut o = Vec::new();
            let mut n = 0;
            for (k, name) in KINDS {
                let (k, name) = (*k, *name);
                let c = count(&f.num(&cat!(&kid(&kid(r, b"kinds"), k), b".count")));
                if c == 0 {
                    continue;
                }
                n += 1;
                if !o.is_empty() {
                    o.extend_from_slice(b", ");
                }
                let bytes = count(&f.num(&cat!(&kid(&kid(r, b"kinds"), k), b".bytes")));
                o.extend_from_slice(&cat!(
                    name,
                    b" ",
                    c.to_string().as_bytes(),
                    b" (",
                    bytes.to_string().as_bytes(),
                    b" bytes)"
                ));
            }
            out.extend_from_slice(&cat!(
                label,
                b": ",
                count(&f.num(&kid(r, b"documents"))).to_string().as_bytes(),
                b" records in ",
                count(&f.num(&kid(r, b"entries"))).to_string().as_bytes(),
                b" entries"
            ));
            if n == 0 {
                out.extend_from_slice(b", nothing beyond them\n");
            } else {
                out.extend_from_slice(&cat!(b"; beyond them: ", &o, b"\n"));
            }
        } else if st == b"unreadable" {
            out.extend_from_slice(&cat!(
                label,
                b": unreadable, so its content cannot be walked\n"
            ));
        } else if st == b"link" {
            out.extend_from_slice(&cat!(
                label,
                b": a symbolic link, which the storage layer does not walk\n"
            ));
        } else if st == b"absent" {
            out.extend_from_slice(&cat!(label, b": absent (not made yet)\n"));
        } else if st == b"none" {
            out.extend_from_slice(&cat!(label, b": none declared\n"));
        }
    }
    out
}

/// store_leftovers_text kinds: one line per root and kind found beyond the documents, and one
/// line for a root it cannot walk; nothing when nothing lies beyond them.
pub fn leftovers_kinds(flat: &[u8]) -> Vec<u8> {
    let f = Flat::new(flat);
    let mut out = Vec::new();
    for (r, label) in [
        (&b"root"[..], &b"root"[..]),
        (&b"fallback"[..], &b"fallback root"[..]),
    ] {
        match root_state(&f, r).as_slice() {
            b"walked" => {
                for (k, name) in KINDS {
                    let c = count(&f.num(&cat!(&kid(&kid(r, b"kinds"), k), b".count")));
                    if c == 0 {
                        continue;
                    }
                    let b = count(&f.num(&cat!(&kid(&kid(r, b"kinds"), k), b".bytes")));
                    out.extend_from_slice(&cat!(
                        label,
                        b": ",
                        name,
                        b": ",
                        c.to_string().as_bytes(),
                        b" (",
                        b.to_string().as_bytes(),
                        b" bytes)\n"
                    ));
                }
            }
            b"unreadable" => out.extend_from_slice(&cat!(
                label,
                b": unreadable, so its content cannot be walked\n"
            )),
            b"link" => out.extend_from_slice(&cat!(
                label,
                b": a symbolic link, which the storage layer does not walk\n"
            )),
            _ => {}
        }
    }
    out
}

/// store_sweep_text kinds: one line per root and kind swept, the folders emptied, the
/// unreadable folders left, and a root it cannot walk.
pub fn sweep_kinds(flat: &[u8]) -> Vec<u8> {
    let f = Flat::new(flat);
    let mut out = Vec::new();
    for (r, label) in [
        (&b"root"[..], &b"root"[..]),
        (&b"fallback"[..], &b"fallback root"[..]),
    ] {
        match root_state(&f, r).as_slice() {
            b"walked" => {
                for (k, name) in KINDS {
                    let c = count(&f.num(&cat!(&kid(&kid(r, b"kinds"), k), b".count")));
                    if c == 0 {
                        continue;
                    }
                    let b = count(&f.num(&cat!(&kid(&kid(r, b"kinds"), k), b".bytes")));
                    out.extend_from_slice(&cat!(
                        label,
                        b": ",
                        name,
                        b": ",
                        c.to_string().as_bytes(),
                        b" (",
                        b.to_string().as_bytes(),
                        b" bytes)\n"
                    ));
                }
                let e = count(&f.num(&kid(r, b"emptied")));
                if e > 0 {
                    out.extend_from_slice(&cat!(
                        label,
                        b": folders emptied: ",
                        e.to_string().as_bytes(),
                        b"\n"
                    ));
                }
                let l = count(&f.num(&kid(r, b"left")));
                if l > 0 {
                    out.extend_from_slice(&cat!(
                        label,
                        b": unreadable folders left: ",
                        l.to_string().as_bytes(),
                        b"\n"
                    ));
                }
            }
            b"unreadable" => out.extend_from_slice(&cat!(
                label,
                b": unreadable, so its content cannot be swept\n"
            )),
            b"link" => out.extend_from_slice(&cat!(
                label,
                b": a symbolic link, which the storage layer does not walk\n"
            )),
            _ => {}
        }
    }
    out
}

/// One sweep answer's totals: the kinds summed, the folders emptied and left, and the guard and
/// link notes.
struct SweepTotals {
    kinds: Vec<(usize, i64, i64)>,
    emptied: i64,
    left: i64,
    skip: Vec<u8>,
}

fn sweep_totals(
    flat: &[u8],
    totals: &mut (i64, i64, i64, i64),
    mode0: &mut Vec<u8>,
    dry: &mut bool,
    stamp: &mut Vec<u8>,
) -> SweepTotals {
    let f = Flat::new(flat);
    if f.nul(b"mode") {
        return SweepTotals {
            kinds: Vec::new(),
            emptied: 0,
            left: 0,
            skip: Vec::new(),
        };
    }
    if mode0.is_empty() {
        *mode0 = f.sv(b"mode");
    }
    if f.bv(b"dry_run") {
        *dry = true;
    }
    if stamp.is_empty() && !f.nul(b"stamp") {
        *stamp = f.sv(b"stamp");
    }
    let mut kinds: Vec<(usize, i64, i64)> = (0..KINDS.len()).map(|i| (i, 0, 0)).collect();
    let mut emptied = 0;
    let mut left = 0;
    let mut skip = Vec::new();
    for (r, label) in [
        (&b"root"[..], &b"root"[..]),
        (&b"fallback"[..], &b"fallback root"[..]),
    ] {
        let st = root_state(&f, r);
        if st == b"unreadable" {
            skip.extend_from_slice(&cat!(
                b"; ",
                label,
                b": unreadable, so its content cannot be swept"
            ));
            continue;
        }
        if st == b"link" {
            skip.extend_from_slice(&cat!(
                b"; ",
                label,
                b": a symbolic link, which the storage layer does not walk"
            ));
            continue;
        }
        if st != b"walked" {
            continue;
        }
        for (i, (k, _)) in KINDS.iter().enumerate() {
            let k = *k;
            let c = count(&f.num(&cat!(&kid(&kid(r, b"kinds"), k), b".count")));
            if c == 0 {
                continue;
            }
            let b = count(&f.num(&cat!(&kid(&kid(r, b"kinds"), k), b".bytes")));
            kinds[i].1 += c;
            kinds[i].2 += b;
            totals.0 += c;
            totals.1 += b;
        }
        emptied += count(&f.num(&kid(r, b"emptied")));
        left += count(&f.num(&kid(r, b"left")));
    }
    totals.2 += emptied;
    totals.3 += left;
    SweepTotals {
        kinds,
        emptied,
        left,
        skip,
    }
}

/// store_sweep_text summary: one sweep answer's kinds, its emptied folders, the unreadable ones
/// it left, and a root it could not walk.
pub fn sweep_summary(flat: &[u8]) -> Vec<u8> {
    sweep_summary_word(flat, b"documents")
}

/// The same summary over the record namespace, saying records where an older drawer says
/// documents.
pub fn sweep_summary_records(flat: &[u8]) -> Vec<u8> {
    sweep_summary_word(flat, b"records")
}

fn sweep_summary_word(flat: &[u8], beyond_word: &[u8]) -> Vec<u8> {
    let mut totals = (0, 0, 0, 0);
    let (mut mode0, mut dry, mut stamp) = (Vec::new(), false, Vec::new());
    let t = sweep_totals(flat, &mut totals, &mut mode0, &mut dry, &mut stamp);
    let mut o = Vec::new();
    let mut n = 0;
    for (i, c, b) in &t.kinds {
        if *c == 0 {
            continue;
        }
        n += 1;
        if !o.is_empty() {
            o.extend_from_slice(b", ");
        }
        o.extend_from_slice(&cat!(
            KINDS[*i].1,
            b" ",
            c.to_string().as_bytes(),
            b" (",
            b.to_string().as_bytes(),
            b" bytes)"
        ));
    }
    let mut out = Vec::new();
    if n == 0 && t.left == 0 {
        out.extend_from_slice(&cat!(b"nothing beyond the ", beyond_word, &t.skip, b"\n"));
    } else if n == 0 {
        out.extend_from_slice(&cat!(
            b"nothing swept, ",
            leaving(t.left).as_bytes(),
            &t.skip,
            b"\n"
        ));
    } else {
        out.extend_from_slice(&cat!(
            &o,
            b"; ",
            plural(t.emptied, "folder", "folders").as_bytes(),
            b" emptied"
        ));
        if t.left > 0 {
            out.extend_from_slice(&cat!(b", ", leaving(t.left).as_bytes()));
        }
        out.extend_from_slice(&cat!(&t.skip, b"\n"));
    }
    out
}

/// One record-shaped sweep or probe flat answer with extra leftover kinds merged into the root:
/// each kind's existing lines replaced by its count and bytes, the folders their removal empties
/// added to its emptied count, and a writing run's stamp named even when the storage sweep moved
/// nothing itself.
pub fn with_extra_leftovers(
    flat: &[u8],
    extras: &[(&[u8], i64, i64)],
    folders: i64,
    stamp: Option<&[u8]>,
    stamp_count: i64,
) -> Vec<u8> {
    let prefixes: Vec<Vec<u8>> = extras
        .iter()
        .map(|(kind, _, _)| cat!(b"root.kinds.", kind, b"."))
        .collect();
    let mut out = Vec::new();
    let mut emptied = false;
    let mut stamped = false;
    for line in ctx_storage::json::lines(flat) {
        if prefixes.iter().any(|p| line.starts_with(p.as_slice())) {
            continue;
        }
        if line.starts_with(b"stamp:") || line.starts_with(b"stamp=") {
            if let Some(s) = stamp.filter(|_| stamp_count > 0) {
                out.extend_from_slice(b"stamp=");
                out.extend_from_slice(s);
                out.push(b'\n');
                stamped = true;
                continue;
            }
        }
        if let Some(value) = line.strip_prefix(b"root.emptied:") {
            let old = String::from_utf8_lossy(value)
                .trim()
                .parse::<i64>()
                .unwrap_or(0);
            out.extend_from_slice(format!("root.emptied:{}\n", old + folders).as_bytes());
            emptied = true;
            continue;
        }
        out.extend_from_slice(line);
        out.push(b'\n');
    }
    if !emptied && folders > 0 {
        out.extend_from_slice(format!("root.emptied:{folders}\n").as_bytes());
    }
    if !stamped {
        if let Some(s) = stamp.filter(|_| stamp_count > 0) {
            out.extend_from_slice(b"stamp=");
            out.extend_from_slice(s);
            out.push(b'\n');
        }
    }
    for (kind, count, bytes) in extras {
        let kind = String::from_utf8_lossy(kind);
        out.extend_from_slice(
            format!("root.kinds.{kind}.count:{count}\nroot.kinds.{kind}.bytes:{bytes}\n")
                .as_bytes(),
        );
    }
    out
}

/// One record-shaped sweep segment's flat answer with the records of no declared container added
/// to its kinds and the folders their removal empties added to its emptied count.
pub fn with_record_leftovers(
    flat: &[u8],
    count: i64,
    bytes: i64,
    folders: i64,
    stamp: Option<&[u8]>,
) -> Vec<u8> {
    with_extra_leftovers(
        flat,
        &[(b"record_leftovers", count, bytes)],
        folders,
        stamp,
        count,
    )
}

/// The probe's JSON answer with the records of no declared container added to its root kinds
/// when any stand.
pub fn with_record_leftovers_json(json: &[u8], count: i64, bytes: i64) -> Vec<u8> {
    if count <= 0 {
        return json.to_vec();
    }
    let Some((root_open, _)) = json_member_object(json, 0, b"root") else {
        return json.to_vec();
    };
    let Some((_, kinds_close)) = json_member_object(json, root_open, b"kinds") else {
        return json.to_vec();
    };
    let mut out = json[..kinds_close].to_vec();
    out.extend_from_slice(
        format!(",\"record_leftovers\":{{\"count\":{count},\"bytes\":{bytes}}}").as_bytes(),
    );
    out.extend_from_slice(&json[kinds_close..]);
    out
}

/// One member object's opening and closing brace offsets inside the object opened at `start`.
fn json_member_object(json: &[u8], start: usize, key: &[u8]) -> Option<(usize, usize)> {
    if json.get(start) != Some(&b'{') {
        return None;
    }
    let mut depth = 0usize;
    let mut i = start;
    while i < json.len() {
        match json[i] {
            b'"' => {
                let open = i;
                i += 1;
                while i < json.len() {
                    if json[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if json[i] == b'"' {
                        break;
                    }
                    i += 1;
                }
                if depth == 1 && &json[open + 1..i] == key {
                    let mut j = i + 1;
                    while j < json.len() && json[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    if json.get(j) == Some(&b':') {
                        j += 1;
                        while j < json.len() && json[j].is_ascii_whitespace() {
                            j += 1;
                        }
                        if json.get(j) == Some(&b'{') {
                            let value_open = j;
                            let mut d = 0usize;
                            let mut k = j;
                            while k < json.len() {
                                match json[k] {
                                    b'"' => {
                                        k += 1;
                                        while k < json.len() {
                                            if json[k] == b'\\' {
                                                k += 2;
                                                continue;
                                            }
                                            if json[k] == b'"' {
                                                break;
                                            }
                                            k += 1;
                                        }
                                    }
                                    b'{' => d += 1,
                                    b'}' => {
                                        d -= 1;
                                        if d == 0 {
                                            return Some((value_open, k));
                                        }
                                    }
                                    _ => {}
                                }
                                k += 1;
                            }
                            return None;
                        }
                    }
                }
            }
            b'{' => depth += 1,
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return None;
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// store_sweep_text items: the items one sweep answer swept over its walked roots.
pub fn sweep_items(flat: &[u8]) -> i64 {
    let f = Flat::new(flat);
    let mut n = 0;
    for r in [&b"root"[..], &b"fallback"[..]] {
        if root_state(&f, r) != b"walked" {
            continue;
        }
        for (k, _) in KINDS {
            n += count(&f.num(&cat!(&kid(&kid(r, b"kinds"), k), b".count")));
        }
    }
    n
}

/// store_sweep_text close: the one closing line over every sweep answer given.
pub fn sweep_close(flats: &[&[u8]]) -> Vec<u8> {
    sweep_close_word(flats, b"documents")
}

/// The same closing line over the record namespace, saying records where an older drawer says
/// documents.
pub fn sweep_close_records(flats: &[&[u8]]) -> Vec<u8> {
    sweep_close_word(flats, b"records")
}

fn sweep_close_word(flats: &[&[u8]], beyond_word: &[u8]) -> Vec<u8> {
    let mut totals = (0, 0, 0, 0);
    let (mut mode0, mut dry, mut stamp) = (Vec::new(), false, Vec::new());
    for flat in flats {
        sweep_totals(flat, &mut totals, &mut mode0, &mut dry, &mut stamp);
    }
    let (ti, tb, te, tl) = totals;
    let verb = if mode0 == b"delete" { "delete" } else { "move" };
    let lt = if tl > 0 {
        format!(", {}", leaving(tl))
    } else {
        String::new()
    };
    let mut out = Vec::new();
    if ti == 0 && tl == 0 {
        if dry {
            out.extend_from_slice(
                format!(
                    "dry run: nothing beyond the {}; nothing to sweep\n",
                    String::from_utf8_lossy(beyond_word)
                )
                .as_bytes(),
            );
        } else {
            out.extend_from_slice(
                format!(
                    "swept: nothing beyond the {}; nothing moved\n",
                    String::from_utf8_lossy(beyond_word)
                )
                .as_bytes(),
            );
        }
    } else if ti == 0 {
        if dry {
            out.extend_from_slice(
                format!(
                    "dry run: nothing to sweep, {}; nothing written\n",
                    leaving(tl)
                )
                .as_bytes(),
            );
        } else {
            out.extend_from_slice(format!("swept: nothing moved, {}\n", leaving(tl)).as_bytes());
        }
    } else if dry {
        out.extend_from_slice(
            format!(
                "dry run: would {} {} ({} bytes) and empty {}{}; nothing written\n",
                verb,
                plural(ti, "item", "items"),
                tb,
                plural(te, "folder", "folders"),
                lt
            )
            .as_bytes(),
        );
    } else if verb == "delete" {
        out.extend_from_slice(
            format!(
                "swept: deleted {} ({} bytes) with no backup kept and emptied {}{}\n",
                plural(ti, "item", "items"),
                tb,
                plural(te, "folder", "folders"),
                lt
            )
            .as_bytes(),
        );
    } else {
        out.extend_from_slice(
            format!(
                "swept: moved {} ({} bytes) into the backup stamped {} and emptied {}{}\n",
                plural(ti, "item", "items"),
                tb,
                String::from_utf8_lossy(&stamp),
                plural(te, "folder", "folders"),
                lt
            )
            .as_bytes(),
        );
    }
    out
}
