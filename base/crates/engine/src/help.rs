//! Help as the engine assembles it: the top table, a module's verb table, a verb's table read
//! from its help file (its usage and help lines, its subcommand sections and their table) or a
//! builtin's from the binary's embedded header block, one section's table, the usage lines only
//! form, and the computed help a help file declaring 'help-from: code' appends, run in process as
//! a bounded child. A verb's section warnings print once per run, as the shell's vh_said kept
//! them.

use ctx_storage::sys::q;

use crate::discovery::{space, trim, Reserved};
use crate::listing::{
    alias_of, builtin_at, config_declared, module_dir, modules, verb_names, Drawer,
};

pub use crate::help_texts::{
    PACKAGE_CATALOG, PACKAGE_CHECK, PACKAGE_GUIDE, PACKAGE_INFO, PACKAGE_INSTALL, PACKAGE_LIST,
    PACKAGE_NEW, PACKAGE_SEARCH, PACKAGE_UNINSTALL, PACKAGE_UPDATE,
};
use crate::stream::{Output, To};

/// The top table's head, the base command lines, and the modules heading; a caller adds the
/// discovered modules or the none line.
fn top_head(to: To, sink: &mut Output) {
    let mut o = TOP_HEAD.to_vec();
    for l in [
        CONFIG_LOAD,
        CONFIG_GET,
        CONFIG_SCHEMA,
        PACKAGE_INSTALL,
        PACKAGE_UNINSTALL,
        PACKAGE_UPDATE,
        PACKAGE_LIST,
        PACKAGE_SEARCH,
        PACKAGE_CATALOG,
        PACKAGE_INFO,
        PACKAGE_GUIDE,
        PACKAGE_NEW,
        PACKAGE_CHECK,
        SEARCH,
    ] {
        o.extend_from_slice(&q(&[l, b"\n"]));
    }
    o.extend_from_slice(TOP_TAIL);
    o.extend_from_slice(b"\nmodules:\n");
    sink.put(to, &o);
}

/// The top table without a drawer: the base commands and `(none discovered)`, as a drawer that
/// lists no module prints it.
pub fn top_none(to: To, sink: &mut Output) {
    top_head(to, sink);
    sink.put(to, b"  (none discovered)\n");
}

/// printf '%-10s': the value padded with blanks to ten bytes.
pub fn pad10(v: &[u8]) -> Vec<u8> {
    let mut o = v.to_vec();
    while o.len() < 10 {
        o.push(b' ');
    }
    o
}

pub const CONFIG_LOAD: &[u8] = b"  ctx config load [--module=<ns>] [--json]  assemble effective workspace configuration; read only";
pub const CONFIG_GET: &[u8] =
    b"  ctx config get <ns>.<key>        read one effective configuration value; read only";
pub const CONFIG_SCHEMA: &[u8] =
    b"  ctx config schema [<ns>] [--json]  show declared configuration schemas; read only";
const SEARCH: &[u8] = b"  ctx search \"<query>\" [flags]     search every module that carries a search verb, one group per module; ctx search --modes lists modes; ctx search config manages search settings";

const TOP_HEAD: &[u8] = b"ctx: the workspace command binder

usage:
  ctx                              this summary
  ctx help [--all]                 this summary; --all also prints every module's help block
  ctx run <cmd> [args...]          run a command through stream compaction; the command's exit code is preserved
  cmd | ctx run                    pipe form: compact a stream
  ctx compose [--check]            compose the generated law layer, or verify it current; --check writes nothing
  ctx init [--dir=<path>] [--extensions=<list|none>] [--non-interactive] [--dry-run]  set up a fresh workspace: the loader, the drawer, the law layer, the LF block, the onboarding, and the chosen extensions
  ctx migrate [--dry-run]          migrate the workspace's record to this ctx's format: the plan and each step's changes (the extension data formats and their upgrades included), a backup and the storage freeze on a run, resuming from the last stamped step
";

const TOP_TAIL: &[u8] = b"  ctx <module> [args...]           dispatch to a module: arguments, streams, and exit code pass through
  ctx <module> help [<verb> [<sub>]]  the module's verb table; one verb's detail with <verb>, one subcommand's with <sub>
";

/// A kept line group: the section and its 'u' or 'h' marker, with the lines it keeps.
type LineGroup = ((Vec<u8>, u8), Vec<Vec<u8>>);

/// Whether a summary or section description carries the help table's old-alias mark: a quiet
/// old alias (or quiet alias) of a new verb, or a gone verb. The usage form teaches the new
/// commands alone, so it skips a verb or section whose header carries the mark.
fn carries_alias_mark(text: &[u8]) -> bool {
    text.starts_with(b"gone:")
        || text
            .windows(b"quiet old alias of".len())
            .any(|w| w == b"quiet old alias of")
        || text
            .windows(b"quiet alias of".len())
            .any(|w| w == b"quiet alias of")
}

/// What the usage form failed to print: an undeclared verb, or an empty collection.
pub enum UsageError {
    Unknown(Vec<u8>),
    Empty,
}

/// One command an alias's summary names: its module, verb, and declared subcommand when the
/// summary names one (`ctx unit note add`, `ctx unit lane report`, `ctx unit start`).
#[derive(Clone, Debug, PartialEq, Eq)]
struct UsageTarget {
    module: Vec<u8>,
    verb: Vec<u8>,
    sub: Option<Vec<u8>>,
}

impl UsageTarget {
    fn depth(&self) -> usize {
        1 + usize::from(self.sub.is_some())
    }
}

/// The words of a summary, split on everything outside a command word.
fn summary_words(text: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut cur = Vec::new();
    for &c in text {
        if c.is_ascii_alphanumeric() || c == b'_' || c == b'-' {
            cur.push(c);
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// The gone usage line of a gone verb: its compact one-line answer, saying gone and where the
/// reader goes instead.
fn gone_usage_line(module: &[u8], verb: &[u8], summary: &[u8]) -> Vec<u8> {
    if module == b"unit" {
        match verb {
            b"audit" => {
                return b"ctx unit audit: gone (the old unit audit; ctx unit check <unit>)".to_vec()
            }
            b"stamp" => {
                return b"ctx unit stamp: gone (the stamp is the --rhythm flag on an act that writes into the unit; ctx rhythm current <unit>)".to_vec()
            }
            b"refresh" => {
                return b"ctx unit refresh: gone (no refresh sweep; ctx unit load <unit>)".to_vec()
            }
            _ => {}
        }
    }
    let rest = summary.strip_prefix(b"gone: ").unwrap_or(summary);
    q(&[b"ctx ", module, b" ", verb, b": gone (", rest, b")"])
}

/// A verb's header block or a help file read once: its summary, its lines before the first
/// subcommand section the verb's, the usage and help lines after one that section's until the
/// next, its computed help marker, and the section defects.
struct Head {
    summary: Vec<u8>,
    /// the declared sections in order, each with its text
    subs: Vec<(Vec<u8>, Vec<u8>)>,
    /// (section, 'u' or 'h') with its kept lines, the verb's under the empty section
    lines: Vec<LineGroup>,
    /// the verb's help-from value
    from: Option<Vec<u8>>,
    /// the section defects, each one warning
    warns: Vec<Vec<u8>>,
}

fn slug(n: &[u8]) -> bool {
    n.first().is_some_and(u8::is_ascii_alphanumeric)
        && n.iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

impl Head {
    fn read_help(file: &[u8]) -> Head {
        Head::parse(
            &std::fs::read(ctx_storage::sys::path_of(file)).unwrap_or_default(),
            false,
        )
    }

    /// The one grammar: the builtin table's embedded header with a '#' before each key, or a
    /// help file's lines with the key at column 0.
    fn parse(bytes: &[u8], hash: bool) -> Head {
        let mut h = Head {
            summary: Vec::new(),
            subs: Vec::new(),
            lines: Vec::new(),
            from: None,
            warns: Vec::new(),
        };
        let (mut sec, mut skip): (Vec<u8>, bool) = (Vec::new(), false);
        let mut recs: Vec<&[u8]> = bytes.split(|&c| c == b'\n').collect();
        if recs.last().is_some_and(|l| l.is_empty()) {
            recs.pop();
        }
        for r in recs {
            // Defense only: trim's C space class already reads the CR, so no plant isolates
            // this line; the CRLF test below proves the behavior, not the strip.
            let r = r.strip_suffix(b"\r").unwrap_or(r);
            let l = if hash {
                if r.first() != Some(&b'#') && r.iter().any(|&c| !space(c)) {
                    break;
                }
                r.strip_prefix(b"# ").unwrap_or(r)
            } else {
                if r.iter().all(|&c| space(c)) {
                    continue;
                }
                r
            };
            if let Some(rest) = l.strip_prefix(b"subcommand: ") {
                let x = trim(rest);
                let name = &x[..x.iter().position(|&c| space(c)).unwrap_or(x.len())];
                let text = trim(&x[name.len()..]);
                skip = true;
                if !slug(name) {
                    h.warns.push(q(&[b"subcommand '", name, b"' breaks the slug rule (letters, digits, underscore, and dash, starting with a letter or digit); its section is ignored"]));
                } else if name == b"help" {
                    h.warns
                        .push(b"help is never a subcommand; its section is ignored".to_vec());
                } else if h.subs.iter().any(|(n, _)| n == name) {
                    h.warns.push(q(&[
                        b"duplicate subcommand shadowed: ",
                        name,
                        b" (the first section wins)",
                    ]));
                } else {
                    skip = false;
                    sec = name.to_vec();
                    h.subs.push((name.to_vec(), text.to_vec()));
                }
                continue;
            }
            if skip {
                continue;
            }
            if let Some(v) = l.strip_prefix(b"summary: ") {
                if h.summary.is_empty() {
                    h.summary = trim(v).to_vec();
                }
            } else if let Some(v) = l.strip_prefix(b"usage: ") {
                h.keep(&sec, b'u', trim(v));
            } else if let Some(v) = l.strip_prefix(b"help: ") {
                h.keep(&sec, b'h', trim(v));
            } else if let Some(v) = l.strip_prefix(b"help-from: ") {
                if !sec.is_empty() {
                    h.warns.push(q(&[
                        b"help-from in subcommand '",
                        &sec,
                        b"' is ignored; the verb's declaration serves every section",
                    ]));
                } else if h.from.is_none() {
                    h.from = Some(trim(v).to_vec());
                }
            }
        }
        h
    }

    fn keep(&mut self, sec: &[u8], k: u8, v: &[u8]) {
        if v.is_empty() {
            return;
        }
        match self
            .lines
            .iter_mut()
            .find(|((s, kk), _)| s == sec && *kk == k)
        {
            Some((_, l)) => l.push(v.to_vec()),
            None => self.lines.push(((sec.to_vec(), k), vec![v.to_vec()])),
        }
    }

    fn kept(&self, sec: &[u8], k: u8) -> &[Vec<u8>] {
        self.lines
            .iter()
            .find(|((s, kk), _)| s == sec && *kk == k)
            .map(|(_, l)| l.as_slice())
            .unwrap_or_default()
    }

    fn block(&self, sec: &[u8], k: u8, head: &[u8]) -> Vec<u8> {
        let l = self.kept(sec, k);
        if l.is_empty() {
            return Vec::new();
        }
        let mut o = q(&[b"\n", head, b":\n"]);
        for x in l {
            o.extend_from_slice(&q(&[b"  ", x, b"\n"]));
        }
        o
    }

    /// The verb's usage and help and its subcommands table.
    fn table(&self, m: &[u8], v: &[u8]) -> Vec<u8> {
        let mut o = self.block(b"", b'u', b"usage");
        o.extend(self.block(b"", b'h', b"help"));
        if self.subs.is_empty() {
            return o;
        }
        o.extend_from_slice(b"\nsubcommands:\n");
        for (n, t) in &self.subs {
            let d = if t.is_empty() {
                self.kept(n, b'u').first().cloned().unwrap_or_default()
            } else {
                t.clone()
            };
            if d.is_empty() {
                o.extend_from_slice(&q(&[b"  ", n, b"\n"]));
            } else {
                o.extend_from_slice(&q(&[b"  ", &pad10(n), b" ", &d, b"\n"]));
            }
        }
        o.extend_from_slice(&q(&[
            b"\ndetail: ctx ",
            m,
            b" help ",
            v,
            b" <subcommand>\n",
        ]));
        o
    }

    /// The verb's usage lines and its declared sections' usage lines, in order, each indented
    /// two spaces under one line. The usage form is a teaching card for the new commands, so it
    /// lists no old alias: a verb whose summary carries the alias mark contributes nothing, and
    /// an alias section of a mixed verb (its description marked) is skipped.
    #[cfg(test)]
    fn usage(&self, o: &mut Vec<u8>) {
        let mut lines = Vec::new();
        self.own_usage(&mut lines);
        for line in lines {
            o.extend_from_slice(&q(&[b"  ", &line, b"\n"]));
        }
    }

    /// The verb's own usage lines and its unmarked declared sections' usage lines, in order.
    fn own_usage(&self, out: &mut Vec<Vec<u8>>) {
        if carries_alias_mark(&self.summary) {
            return;
        }
        for line in self.kept(b"", b'u') {
            out.push(line.clone());
        }
        for (s, t) in &self.subs {
            if carries_alias_mark(t) {
                continue;
            }
            for line in self.kept(s, b'u') {
                out.push(line.clone());
            }
        }
    }

    /// One declared section's table; none for a name no section declares.
    fn section(&self, m: &[u8], v: &[u8], s: &[u8]) -> Option<Vec<u8>> {
        let (_, t) = self.subs.iter().find(|(n, _)| !s.is_empty() && n == s)?;
        let mut o = if t.is_empty() {
            q(&[b"ctx ", m, b" ", v, b" ", s, b"\n"])
        } else {
            q(&[b"ctx ", m, b" ", v, b" ", s, b": ", t, b"\n"])
        };
        o.extend(self.block(s, b'u', b"usage"));
        o.extend(self.block(s, b'h', b"help"));
        Some(o)
    }
}

/// The help of one engine run: its drawer, the reserved set, and the verb whose section
/// warnings already printed.
pub struct Help<'a> {
    pub d: &'a Drawer,
    pub r: &'a Reserved,
    said: Vec<u8>,
}

impl<'a> Help<'a> {
    pub fn new(d: &'a Drawer, r: &'a Reserved) -> Help<'a> {
        Help {
            d,
            r,
            said: Vec::new(),
        }
    }

    /// module_names: the listed modules, discovery's warnings printed.
    pub fn listed(&self, sink: &mut Output) -> Vec<Vec<u8>> {
        let (mods, warns) = modules(self.d, self.r);
        for w in warns {
            sink.err(&q(&[b"ctx: ", &w, b"\n"]));
        }
        mods
    }

    /// A listed module's folder, else its workspace folder as the shell named it.
    pub fn dir_of(&self, m: &[u8]) -> Vec<u8> {
        module_dir(self.d, m).unwrap_or_else(|| q(&[&self.d.modules_root(), b"/", m]))
    }

    /// verb_names: a module's verbs.
    pub fn verbs(&self, md: &[u8]) -> Vec<Vec<u8>> {
        verb_names(self.d, md)
    }

    /// A module's summary: the binary's manifest for a builtin, the module file otherwise.
    fn module_summary(&self, md: &[u8]) -> Vec<u8> {
        match builtin_at(self.d, md) {
            Some(b) => b.summary(),
            None => crate::discovery::manifest(&q(&[md, b"/module"]))
                .map(|m| m.summary)
                .unwrap_or_default(),
        }
    }

    /// A verb's summary: the binary's header block for a builtin, the config summary for a
    /// module's declared config verb, the help file otherwise.
    fn verb_summary(&self, md: &[u8], v: &[u8]) -> Vec<u8> {
        match builtin_at(self.d, md) {
            Some(b) => b
                .verb(v)
                .map(|x| crate::discovery::field(x.head, b"summary"))
                .unwrap_or_default(),
            None if v == b"config" && config_declared(md) => {
                b"module configuration (load, get, set, unset, schema)".to_vec()
            }
            None => self.read_head(md, v).summary,
        }
    }

    /// verb_exists: a builtin's table, else the module's own declared verbs.
    pub fn verb_exists(&self, md: &[u8], verb: &[u8]) -> bool {
        if let Some(b) = builtin_at(self.d, md) {
            return verb != b"help" && b.verb(verb).is_some();
        }
        self.verbs(md).iter().any(|v| v == verb)
    }

    /// The note an aliased module carries: ' (alias of <original> from extension <extension>)'.
    fn alias_note(&self, m: &[u8]) -> Vec<u8> {
        match alias_of(self.d, m) {
            Some((o, p))
                if !o
                    .iter()
                    .chain(&p)
                    .any(|&c| matches!(c, b' ' | b'\t' | b'\n')) =>
            {
                q(&[b" (alias of ", &o, b" from extension ", &p, b")"])
            }
            _ => Vec::new(),
        }
    }

    pub fn top(&self, to: To, sink: &mut Output) {
        top_head(to, sink);
        let mods = self.listed(sink);
        if mods.is_empty() {
            sink.put(to, b"  (none discovered)\n");
            return;
        }
        let mut o = Vec::new();
        for n in mods {
            let s = self.module_summary(&self.dir_of(&n));
            o.extend_from_slice(&q(&[
                b"  ",
                &pad10(&n),
                b" ",
                &s,
                &self.alias_note(&n),
                b"\n",
            ]));
        }
        sink.put(to, &o);
    }

    pub fn module(&self, m: &[u8], to: To, sink: &mut Output) {
        let md = self.dir_of(m);
        let s = self.module_summary(&md);
        sink.put(
            to,
            &q(&[
                b"ctx ",
                m,
                b": ",
                &s,
                &self.alias_note(m),
                b"\n\nusage:\n  ctx ",
                m,
                b" <verb> [args...]\n  ctx ",
                m,
                b" help [<verb> [<sub>]]\n",
            ]),
        );
        let verbs = self.verbs(&md);
        let mut o = b"\nverbs:\n".to_vec();
        if verbs.is_empty() {
            o.extend_from_slice(b"  (none)\n");
            sink.put(to, &o);
            return;
        }
        for v in &verbs {
            o.extend_from_slice(&q(&[
                b"  ",
                &pad10(v),
                b" ",
                &self.verb_summary(&md, v),
                b"\n",
            ]));
        }
        o.extend_from_slice(&q(&[b"\ndetail: ctx ", m, b" help <verb>\n"]));
        sink.put(to, &o);
    }

    /// A verb's header block: the binary's table for a builtin, the help file for a declared
    /// command; its section warnings printed unless they already printed in this run or the read
    /// is quiet.
    fn read_head(&self, md: &[u8], v: &[u8]) -> Head {
        match builtin_at(self.d, md).and_then(|b| b.verb(v)) {
            Some(x) => Head::parse(x.head, true),
            None => Head::read_help(&q(&[md, b"/help/", v])),
        }
    }

    fn head(&self, m: &[u8], md: &[u8], v: &[u8], quiet: bool, sink: &mut Output) -> Head {
        let h = self.read_head(md, v);
        if !quiet {
            for w in &h.warns {
                sink.put(To::Err, &q(&[b"ctx: ", m, b" ", v, b": ", w, b"\n"]));
            }
        }
        h
    }

    fn quiet(&self, md: &[u8], v: &[u8]) -> bool {
        self.said == q(&[md, b"/", v])
    }

    fn mark(&mut self, md: &[u8], v: &[u8]) {
        self.said = q(&[md, b"/", v]);
    }

    /// The one-line usage lines of a resolved target: a target naming a subcommand takes that
    /// section's lines alone, a bare target its verb's own lines.
    fn target_usage(&self, t: &UsageTarget) -> Vec<Vec<u8>> {
        let md = self.dir_of(&t.module);
        if !self.verb_exists(&md, &t.verb) {
            return Vec::new();
        }
        let h = self.read_head(&md, &t.verb);
        match &t.sub {
            Some(sub) => h.kept(sub, b'u').to_vec(),
            None => h.kept(b"", b'u').to_vec(),
        }
    }

    /// The commands an alias's summary or section text names, from its `quiet old alias of` or
    /// `quiet alias of` phrase: each `ctx <module> <verb> [<subcommand>]` mention, the longer
    /// path before a shorter one within one text so a specific command stands before the generic
    /// read beside it, or a single bare word naming a declared verb or subcommand.
    fn usage_targets(&self, m: &[u8], v: &[u8], head: &Head, text: &[u8]) -> Vec<UsageTarget> {
        let words = summary_words(text);
        let mut start = None;
        for (i, w) in words.iter().enumerate() {
            let old = w == b"quiet"
                && words.get(i + 1).map(Vec::as_slice) == Some(b"old")
                && words.get(i + 2).map(Vec::as_slice) == Some(b"alias")
                && words.get(i + 3).map(Vec::as_slice) == Some(b"of");
            let plain = w == b"quiet"
                && words.get(i + 1).map(Vec::as_slice) == Some(b"alias")
                && words.get(i + 2).map(Vec::as_slice) == Some(b"of");
            if old {
                start = Some(i + 4);
                break;
            }
            if plain {
                start = Some(i + 3);
                break;
            }
        }
        let Some(start) = start else {
            return Vec::new();
        };
        let rest = &words[start..];
        let mut targets: Vec<UsageTarget> = Vec::new();
        if rest.len() == 1 && rest[0] != b"ctx" {
            let word = rest[0].clone();
            if head.subs.iter().any(|(n, _)| *n == word) {
                targets.push(UsageTarget {
                    module: m.to_vec(),
                    verb: v.to_vec(),
                    sub: Some(word),
                });
            } else {
                let md = self.dir_of(m);
                if self.verb_exists(&md, &word) {
                    targets.push(UsageTarget {
                        module: m.to_vec(),
                        verb: word,
                        sub: None,
                    });
                }
            }
            return targets;
        }
        let mut i = 0;
        while i < rest.len() {
            if rest[i] != b"ctx" || i + 2 >= rest.len() {
                i += 1;
                continue;
            }
            let module = rest[i + 1].clone();
            let verb = rest[i + 2].clone();
            let md = self.dir_of(&module);
            if !self.verb_exists(&md, &verb) {
                i += 3;
                continue;
            }
            let th = self.read_head(&md, &verb);
            let mut sub = None;
            let mut taken = 3;
            if let Some(cand) = rest.get(i + 3) {
                if th.subs.iter().any(|(n, _)| n == cand) {
                    sub = Some(cand.clone());
                    taken = 4;
                }
            }
            targets.push(UsageTarget { module, verb, sub });
            i += taken;
        }
        targets.sort_by_key(|t| std::cmp::Reverse(t.depth()));
        targets
    }

    fn verb_is_old(&self, md: &[u8], v: &[u8]) -> bool {
        let h = self.read_head(md, v);
        h.summary.starts_with(b"gone:") || carries_alias_mark(&h.summary)
    }

    /// Push one usage line unless already collected, keeping first-seen order.
    fn push_usage_line(lines: &mut Vec<Vec<u8>>, line: Vec<u8>) {
        if !line.is_empty() && !lines.iter().any(|l| l.as_slice() == line.as_slice()) {
            lines.push(line);
        }
    }

    /// usage: `ctx <module> help --usage [<verb>...]` renders only the declared usage lines from the
    /// builtin header blocks or the module's help files, named verbs in argv order or every module
    /// verb in table order when none, each verb's declared subcommand usage lines after it, no
    /// summaries or help prose and no help-from hook. An old alias explicitly asked for resolves
    /// to the usage lines of the command it stands for (a group alias to the distinct target lines
    /// of its alias subcommands in section order), a gone verb prints its gone line, and a call
    /// that collects no line refuses rc 1 instead of printing an empty list. Err names the first
    /// undeclared verb.
    pub fn usage(
        &mut self,
        m: &[u8],
        md: &[u8],
        verbs: &[Vec<u8>],
        sink: &mut Output,
    ) -> Result<(), UsageError> {
        let selected: Vec<Vec<u8>> = if verbs.is_empty() {
            let all = self.verbs(md);
            let own: Vec<Vec<u8>> = all
                .iter()
                .filter(|v| !self.verb_is_old(md, v))
                .cloned()
                .collect();
            if own.is_empty() {
                all
            } else {
                own
            }
        } else {
            verbs.to_vec()
        };
        for v in &selected {
            if !self.verb_exists(md, v) {
                return Err(UsageError::Unknown(v.clone()));
            }
        }
        let mut lines: Vec<Vec<u8>> = Vec::new();
        for v in &selected {
            let h = self.head(m, md, v, self.quiet(md, v), sink);
            self.mark(md, v);
            if h.summary.starts_with(b"gone:") {
                Self::push_usage_line(&mut lines, gone_usage_line(m, v, &h.summary));
                continue;
            }
            if carries_alias_mark(&h.summary) {
                let mut targets = self.usage_targets(m, v, &h, &h.summary);
                if targets.is_empty() {
                    for (_sub, text) in &h.subs {
                        if carries_alias_mark(text) {
                            let mut found = self.usage_targets(m, v, &h, text);
                            targets.append(&mut found);
                        }
                    }
                }
                for target in targets {
                    for line in self.target_usage(&target) {
                        Self::push_usage_line(&mut lines, line);
                    }
                }
                continue;
            }
            h.own_usage(&mut lines);
        }
        if lines.is_empty() {
            sink.err(&q(&[
                b"refused: help usage: ",
                m,
                b" has no usage lines to show\n",
            ]));
            return Err(UsageError::Empty);
        }
        let mut o = b"usage:\n".to_vec();
        for line in &lines {
            o.extend_from_slice(&q(&[b"  ", line, b"\n"]));
        }
        sink.put(To::Out, &o);
        Ok(())
    }

    pub fn verb(&mut self, m: &[u8], v: &[u8], to: To, sink: &mut Output) {
        let md = self.dir_of(m);
        if v == b"config" && config_declared(&md) {
            sink.put(
                to,
                &q(&[
                    b"ctx ",
                    m,
                    b" config: module configuration (load, get, set, unset, schema)\n",
                ]),
            );
            sink.put(
                to,
                &crate::config::assembly::module_table(m, &q(&[b"ctx ", m, b" config"])),
            );
            self.mark(&md, v);
            return;
        }
        sink.put(
            to,
            &q(&[
                b"ctx ",
                m,
                b" ",
                v,
                b": ",
                &self.verb_summary(&md, v),
                b"\n",
            ]),
        );
        let h = self.head(m, &md, v, self.quiet(&md, v), sink);
        sink.put(to, &h.table(m, v));
        self.mark(&md, v);
        self.hook(m, &md, v, b"", to, sink);
    }

    /// show_sub_help: a declared section's table, then the verb's computed help for it.
    pub fn sub(&mut self, m: &[u8], v: &[u8], s: &[u8], to: To, sink: &mut Output) {
        let md = self.dir_of(m);
        if v == b"config" && config_declared(&md) {
            if let Some(t) =
                crate::config::assembly::module_section(m, &q(&[b"ctx ", m, b" config"]), s)
            {
                sink.put(to, &t);
            }
            self.mark(&md, v);
            return;
        }
        let h = self.head(m, &md, v, self.quiet(&md, v), sink);
        if let Some(t) = h.section(m, v, s) {
            sink.put(to, &t);
        }
        self.mark(&md, v);
        self.hook(m, &md, v, s, to, sink);
    }

    /// verb_subs: the declared section names, their warnings printed once in this run.
    pub fn subs(&mut self, m: &[u8], md: &[u8], v: &[u8], sink: &mut Output) -> Vec<Vec<u8>> {
        if v == b"config" && config_declared(md) {
            return vec![
                b"load".to_vec(),
                b"get".to_vec(),
                b"set".to_vec(),
                b"unset".to_vec(),
                b"schema".to_vec(),
            ];
        }
        let h = self.head(m, md, v, self.quiet(md, v), sink);
        self.mark(md, v);
        h.subs.into_iter().map(|(n, _)| n).collect()
    }

    /// verb_help_hook: a verb declaring 'help-from: code' run once in help mode, in process;
    /// any other value warns and the table stands.
    fn hook(&self, m: &[u8], md: &[u8], v: &[u8], s: &[u8], to: To, sink: &mut Output) {
        let Some(from) = self.read_head(md, v).from.filter(|f| !f.is_empty()) else {
            return;
        };
        if from != b"code" {
            sink.err(&q(&[
                b"ctx: ",
                m,
                b" ",
                v,
                b": help-from '",
                &from,
                b"' is not code; the header table stands\n",
            ]));
            return;
        }
        if let Some(c) = crate::discovery::manifest(&q(&[md, b"/module"]))
            .ok()
            .and_then(|man| man.commands.into_iter().find(|c| c.name == v))
        {
            crate::helphook::run_decl(self.d, m, md, v, s, to == To::Err, &c, sink);
        }
    }

    /// show_module_help_blocks: every listed module's table under its `module <name>:` line,
    /// from the workspace root; false when the root cannot be entered.
    pub fn blocks(&self, sink: &mut Output) -> bool {
        let mods = self.listed(sink);
        if mods.is_empty() {
            return true;
        }
        if !crate::root::enter_root(&self.d.root) {
            sink.err(&q(&[
                b"ctx: cannot enter workspace root: ",
                &self.d.root,
                b"\n",
            ]));
            return false;
        }
        for n in mods {
            sink.put(To::Out, &q(&[b"\nmodule ", &n, b":\n"]));
            self.module(&n, To::Out, sink);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::Head;

    fn head(text: &str) -> Head {
        Head::parse(text.as_bytes(), true)
    }

    // The strip beside this behavior is redundant with trim's C space class: removing the strip
    // alone stays green. The test pins the answer, and the strip stays as defense.
    #[test]
    fn reads_lf_and_crlf_help_alike() {
        let lf = b"summary: greet someone\nusage: ctx twin greet <name>\nhelp: prints a greeting\nsubcommand: loud the greeting in capitals\nusage: ctx twin greet loud <name>\n";
        let mut crlf = Vec::with_capacity(lf.len() + 6);
        for &c in lf {
            if c == b'\n' {
                crlf.push(b'\r');
            }
            crlf.push(c);
        }
        let a = Head::parse(lf, false);
        let b = Head::parse(&crlf, false);
        assert_eq!(a.summary, b.summary);
        assert_eq!(a.subs, b.subs);
        assert_eq!(a.lines, b.lines);
        assert_eq!(a.from, b.from);
        assert_eq!(a.warns, b.warns);
        assert_eq!(a.table(b"twin", b"greet"), b.table(b"twin", b"greet"));
        assert_eq!(
            a.section(b"twin", b"greet", b"loud").unwrap_or_default(),
            b.section(b"twin", b"greet", b"loud").unwrap_or_default()
        );
    }

    #[test]
    fn reads_the_leading_block_and_its_sections() {
        let h = head("#!/bin/sh\n# summary: s\n# usage: ctx m v a\n# help: h1\n# help-from: code\n# subcommand: one first\n# usage: ctx m v one\n# subcommand: help\n# usage: dropped\n# subcommand: one again\n# subcommand: two\n# help-from: x\nbody\n# usage: late\n");
        assert_eq!(h.summary, b"s");
        assert_eq!(String::from_utf8_lossy(&h.table(b"m", b"v")), "\nusage:\n  ctx m v a\n\nhelp:\n  h1\n\nsubcommands:\n  one        first\n  two\n\ndetail: ctx m help v <subcommand>\n");
        assert_eq!(h.from.as_deref(), Some(&b"code"[..]));
        assert_eq!(h.warns.len(), 3);
        assert_eq!(
            String::from_utf8_lossy(&h.section(b"m", b"v", b"one").unwrap_or_default()),
            "ctx m v one: first\n\nusage:\n  ctx m v one\n"
        );
        assert!(h.section(b"m", b"v", b"").is_none() && h.section(b"m", b"v", b"three").is_none());
    }

    #[test]
    fn usage_lines_keep_the_verb_and_every_section_in_order() {
        let h = head("# summary: s\n# usage: ctx m v <arg>\n# help: detail\n# subcommand: one first\n# usage: ctx m v one <x>\n# help: one help\n# subcommand: two\n# usage: ctx m v two [--y]\n");
        let mut o = b"usage:\n".to_vec();
        h.usage(&mut o);
        assert_eq!(
            String::from_utf8_lossy(&o),
            "usage:\n  ctx m v <arg>\n  ctx m v one <x>\n  ctx m v two [--y]\n"
        );
    }

    #[test]
    fn usage_skips_marked_old_aliases_and_gone_verbs_but_keeps_new_sections() {
        let h = head("# summary: finding operations with quiet old alias subcommands (settle, add)\n# usage: ctx unit finding <subcommand> <unit>\n# subcommand: settle settle a finding\n# usage: ctx unit finding settle <unit> <NAME>\n# subcommand: add add a finding (quiet old alias of settle)\n# usage: ctx unit finding add <unit> <NAME> --summary=x\n");
        let mut o = b"usage:\n".to_vec();
        h.usage(&mut o);
        assert_eq!(
            String::from_utf8_lossy(&o),
            "usage:\n  ctx unit finding <subcommand> <unit>\n  ctx unit finding settle <unit> <NAME>\n"
        );
        let gone = head("# summary: gone: the old unit audit; prints one line naming ctx unit check\n# usage: ctx unit audit <slug>\n");
        let mut go = b"usage:\n".to_vec();
        gone.usage(&mut go);
        assert_eq!(String::from_utf8_lossy(&go), "usage:\n");
        let unmarked = head("# summary: add a finding (an alias without a mark)\n# usage: ctx unit finding add <unit> <NAME>\n");
        let mut un = b"usage:\n".to_vec();
        unmarked.usage(&mut un);
        assert_eq!(
            String::from_utf8_lossy(&un),
            "usage:\n  ctx unit finding add <unit> <NAME>\n"
        );
    }

    #[test]
    fn reads_a_help_file_without_the_hash() {
        let h = Head::parse(
            b"summary: the command\n\nusage: ctx m v <arg>\nhelp: one detail\nhelp-from: code\nsubcommand: add declare one\nusage: ctx m v add <slug>\nhelp: the add section\n",
            false,
        );
        assert_eq!(h.summary, b"the command");
        assert_eq!(String::from_utf8_lossy(&h.table(b"m", b"v")), "\nusage:\n  ctx m v <arg>\n\nhelp:\n  one detail\n\nsubcommands:\n  add        declare one\n\ndetail: ctx m help v <subcommand>\n");
        assert_eq!(h.from.as_deref(), Some(&b"code"[..]));
        assert_eq!(String::from_utf8_lossy(&h.section(b"m", b"v", b"add").unwrap_or_default()), "ctx m v add: declare one\n\nusage:\n  ctx m v add <slug>\n\nhelp:\n  the add section\n");
    }
}
