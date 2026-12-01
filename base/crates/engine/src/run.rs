//! The run engine (ctx run): a command run with its stdout and stderr captured into files of the
//! drawer's scratch whose names are removed before it runs, in the caller's working folder, or a
//! piped stream captured the same way; a stream holding a NUL in its first 8000 bytes passed
//! through; ANSI escapes stripped before the selection; a filter selected (an explicit one, the
//! '# command:' directives over the command line, the '# match:' signatures over the first 40
//! lines, the default; the run module's builtin filters first, then the other modules by name)
//! and answered in process when the binary carries it, else run as awk -f with COMPACT_EXIT; the
//! fail safe, notice only, and recovery guards; --stats; the stderr cap; the command's exit
//! status. Every value the shell held in a command substitution reads as one: its NUL bytes
//! dropped and its trailing newlines removed.

use std::ffi::OsString;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::process::{Command, Stdio};

use ctx_storage::sys::{env_bytes, is_dir, is_file, mkdir_p, os_bytes, path_of, q, writable};

use crate::discovery;
use crate::ere::Ere;
use crate::filter_rules;
use crate::listing::{filter_modules, module_dir, Drawer};
use crate::run_filters;

const USAGE: &[u8] = b"usage: ctx run [--filter=NAME] [--stats] [--diagnose] [cmd [args...]]\nenv: COMPACT_DISABLE=1 bypasses compaction; COMPACT_DEBUG=1 reports the selection\n";

/// Bytes on stdout as the shell's printf wrote a filtered output: a broken pipe ends the run by
/// SIGPIPE unless the caller ignored or blocked it; any other refused write is passed over.
fn out(b: &[u8]) {
    if b.is_empty() {
        return;
    }
    if let Err(e) = ctx_storage::sys::stdout_writer().and_then(|mut o| o.write_all(b)) {
        if e.kind() == std::io::ErrorKind::BrokenPipe && ctx_storage::entry::pipe_kills() {
            ctx_storage::sys::die_by(13);
        }
    }
}

/// Bytes on stdout as the shell's `cat <&7 || :` passed the raw stream: a refused write, a
/// broken pipe included, ends the copy and never the run, which still writes the command's
/// stderr and answers its exit code.
fn out_raw(b: &[u8]) {
    if let Ok(mut o) = ctx_storage::sys::stdout_writer() {
        let _ = o.write_all(b);
    }
}

fn err(b: &[u8]) {
    let _ = std::io::stderr().write_all(b);
}

/// A command substitution's value: NUL bytes dropped, trailing newlines removed.
pub(crate) fn cmdsub(b: &[u8]) -> Vec<u8> {
    let mut v: Vec<u8> = b.iter().copied().filter(|&c| c != 0).collect();
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    v
}

/// The lines `printf '%s\n' "$v"` feeds a program: the value split at its newlines.
fn records(v: &[u8]) -> impl Iterator<Item = &[u8]> {
    v.split(|&c| c == b'\n')
}

/// awk's gsub(/\033\[[0-9;]*[a-zA-Z]/, "") over every line of the value, under the C locale.
fn strip_ansi(v: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(v.len());
    let mut i = 0;
    while i < v.len() {
        if v[i] == 0x1b && v.get(i + 1) == Some(&b'[') {
            let mut j = i + 2;
            while j < v.len() && (v[j].is_ascii_digit() || v[j] == b';') {
                j += 1;
            }
            if j < v.len() && v[j].is_ascii_alphabetic() {
                i = j + 1;
                continue;
            }
        }
        o.push(v[i]);
        i += 1;
    }
    o
}

/// basename <arg>, as the shell's $(basename "$arg") reads it: an argument opening with a dash
/// is an option the utility refuses, so the value is empty.
fn basename(a: &[u8]) -> Vec<u8> {
    if a.first() == Some(&b'-') {
        return Vec::new();
    }
    let t = {
        let mut e = a.len();
        while e > 1 && a[e - 1] == b'/' {
            e -= 1;
        }
        &a[..e]
    };
    if t.is_empty() || t == b"/" {
        return t.to_vec();
    }
    cmdsub(&ctx_storage::sys::program_name(t))
}

fn base_of(p: &[u8]) -> &[u8] {
    p.rsplit(|&c| c == b'/').next().unwrap_or(p)
}

/// directive_value <name> <file>: the first '# <name>: ' line anywhere in the file, the value
/// after it trimmed of its blanks.
fn directive(file: &[u8], name: &[u8]) -> Vec<u8> {
    let Ok(b) = std::fs::read(path_of(file)) else { return Vec::new() };
    let prefix = q(&[b"# ", name, b": "]);
    b.split(|&c| c == b'\n')
        .find_map(|l| l.strip_prefix(prefix.as_slice()))
        .map(|v| crate::discovery::trim(v).to_vec())
        .unwrap_or_default()
}

/// The filters a glob `<dir>/*.awk` lists, in byte order, each a file.
fn awk_files(dir: &[u8]) -> Vec<Vec<u8>> {
    let mut v: Vec<Vec<u8>> = ctx_storage::sys::names(dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.first() != Some(&b'.') && n.ends_with(b".awk"))
        .map(|n| q(&[dir, b"/", &n]))
        .filter(|f| is_file(f))
        .collect();
    v.sort();
    v
}

/// The files a glob `<dir>/*` lists, in byte order, each a file.
fn every_file(dir: &[u8]) -> Vec<Vec<u8>> {
    let mut v: Vec<Vec<u8>> = ctx_storage::sys::names(dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.first() != Some(&b'.'))
        .map(|n| q(&[dir, b"/", &n]))
        .filter(|f| is_file(f))
        .collect();
    v.sort();
    v
}

/// $0 ~ ENVIRON["COMPACT_PAT"] over the value's lines: the first matching line, none when no line
/// matches or the pattern is one awk refuses.
fn first_match<'a>(pat: &[u8], v: &'a [u8]) -> Option<&'a [u8]> {
    let e = Ere::new(pat)?;
    records(v).find(|l| e.is_match(l))
}

/// The selected filter: one the binary carries, a module's file run as awk -f, or a manifest
/// filter's declared program with its rules.
enum Pick {
    Stream(&'static run_filters::Stream),
    File(Vec<u8>),
    Decl { label: Vec<u8>, md: Vec<u8>, program: Vec<u8>, args: Vec<Vec<u8>>, rules: filter_rules::Rules },
}

impl Pick {
    fn name(&self) -> Vec<u8> {
        match self {
            Pick::Stream(s) => s.name.to_vec(),
            Pick::File(f) => base_of(f).to_vec(),
            Pick::Decl { label, .. } => label.clone(),
        }
    }

    fn format_only(&self) -> bool {
        match self {
            Pick::Stream(s) => s.format_only,
            Pick::File(f) => !directive(f, b"format-only").is_empty(),
            Pick::Decl { rules, .. } => rules.format_only,
        }
    }

    fn merged(&self) -> bool {
        match self {
            Pick::Stream(_) => false,
            Pick::File(f) => directive(f, b"stream") == b"merged",
            Pick::Decl { rules, .. } => rules.merged,
        }
    }

    fn run(&self, clean: &[u8], status: i32) -> Vec<u8> {
        match self {
            Pick::Stream(s) => (s.reduce)(clean),
            Pick::File(f) => run_filter(f, clean, status),
            Pick::Decl { md, program, args, .. } => run_decl(md, program, args, clean, status),
        }
    }
}

struct Run {
    d: Drawer,
    filters: Vec<u8>,
    tmpdir: Vec<u8>,
    stats: bool,
    debug: bool,
    modules: std::cell::OnceCell<Vec<(Vec<u8>, Vec<u8>)>>,
}

/// What the command or the pipe left: its exit status, its captured stdout (the handle the
/// exact copy reads), and its stderr's command substitution value.
struct Capture {
    status: i32,
    stdout: File,
    stderr: Vec<u8>,
    merged: bool,
    raw: Vec<u8>,
}

impl Run {
    /// The filter modules with their folders, listed once.
    fn filter_modules(&self) -> Vec<(Vec<u8>, Vec<u8>)> {
        self.modules
            .get_or_init(|| {
                let r = self.d.reserved();
                filter_modules(&self.d, &r).into_iter().filter_map(|n| module_dir(&self.d, &n).map(|fd| (n, fd))).collect()
            })
            .clone()
    }

    fn modules_present(&self) -> bool {
        is_dir(&self.d.modules_root()) || is_dir(&self.d.extension_root())
    }

    fn diagnose(&self) {
        let mut o = q(&[b"ctx run: runner compaction diagnostics\n  workspace root:  ", &self.d.root, b"\n"]);
        let w: &[u8] = if writable(&self.tmpdir) { b"writable" } else { b"not writable" };
        o.extend_from_slice(&q(&[b"  temp directory:  ", &self.tmpdir, b" (", w, b")\n  capture mode:    anonymous (names removed before the command)\n"]));
        let or0 = |n: &str| {
            let v = env_bytes(n);
            if v.is_empty() {
                b"0".to_vec()
            } else {
                v
            }
        };
        o.extend_from_slice(&q(&[b"  bypass config:   COMPACT_DISABLE=", &or0("COMPACT_DISABLE"), b" COMPACT_DEBUG=", &or0("COMPACT_DEBUG"), b"\n"]));
        let names = |dir: &[u8]| -> Vec<u8> {
            every_file(dir).iter().flat_map(|f| {
                let b = base_of(f);
                q(&[b" ", b.strip_suffix(b".awk").unwrap_or(b)])
            }).collect()
        };
        let bf: Vec<u8> = run_filters::streams()
            .iter()
            .flat_map(|s| q(&[b" ", s.name.strip_suffix(b".awk").unwrap_or(s.name)]))
            .collect();
        o.extend_from_slice(&q(&[b"  builtin filters:", if bf.is_empty() { b" (none)" } else { &bf }, b"\n"]));
        let mut count = 0;
        for (bn, fd) in self.filter_modules() {
            if let Ok(m) = discovery::manifest(&q(&[&fd, b"/module"])) {
                if !m.filters.is_empty() {
                    let list: Vec<u8> = m.filters.iter().flat_map(|f| q(&[b" ", &f.name])).collect();
                    count += m.filters.len();
                    o.extend_from_slice(&q(&[b"  module filters (", &bn, b"):", &list, b"\n"]));
                    continue;
                }
            }
            let dir = q(&[&fd, b"/filters"]);
            if is_dir(&dir) {
                count += every_file(&dir).len();
                o.extend_from_slice(&q(&[b"  module filters (", &bn, b"):", &names(&dir), b"\n"]));
            }
        }
        if count == 0 {
            o.extend_from_slice(b"  module filters:  (none)\n");
        }
        out(&o);
    }

    fn debug(&self, line: &[u8]) {
        if self.debug {
            err(&q(&[b"[ctx: debug: ", line, b"]\n"]));
        }
    }

    /// A manifest filter's rules file, or empty rules when it has none.
    fn rules(&self, bn: &[u8], fd: &[u8], name: &[u8]) -> filter_rules::Rules {
        let file = q(&[fd, b"/filter-rules/", name]);
        if !is_file(&file) {
            return filter_rules::Rules::default();
        }
        match filter_rules::read(&file) {
            Ok(r) => r,
            Err(e) => {
                err(&q(&[b"ctx: filter ", bn, b"/", name, b": ", &e, b"; the filter claims nothing"]));
                filter_rules::Rules::default()
            }
        }
    }

    /// locate_filter: an explicit name over the binary's builtin filters first, then the modules.
    fn locate(&self, name: &[u8]) -> Option<Pick> {
        if let Some(s) = run_filters::find(name) {
            return Some(Pick::Stream(s));
        }
        for (bn, fd) in self.filter_modules() {
            match discovery::manifest(&q(&[&fd, b"/module"])) {
                Ok(m) if !m.filters.is_empty() => {
                    if let Some(f) = m.filters.into_iter().find(|f| f.name == name) {
                        let rules = self.rules(&bn, &fd, &f.name);
                        let label = q(&[&bn, b"/", &name]);
                        return Some(Pick::Decl { label, md: fd, program: f.program, args: f.args, rules });
                    }
                }
                _ => {
                    let dir = q(&[&fd, b"/filters"]);
                    if let Some(f) = [q(&[&dir, b"/", name, b".awk"]), q(&[&dir, b"/", name])].into_iter().find(|f| is_file(f)) {
                        return Some(Pick::File(f));
                    }
                }
            }
        }
        None
    }

    /// One claim's selection: the first match wins, a later one warns as a shadow.
    fn claim(&self, sel: &mut Option<Pick>, pick: Pick, how: &[u8], shown: &[u8]) {
        let label = pick.name();
        match sel {
            Some(prev) => {
                let prev = prev.name();
                err(&q(&[b"[ctx: shadow warning: ", &prev, b" and ", &label, b" both claim: ", shown, b"]\n"]));
            }
            None => {
                self.debug(&q(&[b"selected ", &label, b" (", how, shown, b")"]));
                *sel = Some(pick);
            }
        }
    }

    /// The module filters' claims of one kind, a manifest's filters in line order or the old
    /// folder's files in file name order; the first match wins, a later one warns as a shadow.
    fn claims(&self, sel: &mut Option<Pick>, kind: u8, hit: impl Fn(&[u8]) -> bool, how: &[u8], said: &[u8]) {
        for (bn, fd) in self.filter_modules() {
            if let Ok(m) = discovery::manifest(&q(&[&fd, b"/module"])) {
                if !m.filters.is_empty() {
                    for f in m.filters {
                        let rules = self.rules(&bn, &fd, &f.name);
                        let pattern = if kind == b'c' { rules.command.clone() } else { rules.signature.clone() };
                        if pattern.is_empty() || !hit(&pattern) {
                            continue;
                        }
                        let shown = if said.is_empty() { pattern.as_slice() } else { said };
                        let label = q(&[&bn, b"/", &f.name]);
                        self.claim(sel, Pick::Decl { label, md: fd.clone(), program: f.program, args: f.args, rules }, how, shown);
                    }
                    continue;
                }
            }
            for f in awk_files(&q(&[&fd, b"/filters"])) {
                let pat = directive(&f, if kind == b'c' { b"command" } else { b"match" });
                if pat.is_empty() || !hit(&pat) {
                    continue;
                }
                let rel = q(&[&bn, b"/", base_of(&f)]);
                let shown: &[u8] = if said.is_empty() { &pat } else { said };
                if directive(&f, b"ctx-filter-priority") == b"over" {
                    self.debug(&q(&[b"selected ", &rel, b" (", how, shown, b", priority over)"]));
                    *sel = Some(Pick::File(f));
                } else if let Some(prev) = sel {
                    let prev = prev.name();
                    err(&q(&[b"[ctx: shadow warning: ", &prev, b" and ", &rel, b" both claim: ", shown, b"]\n"]));
                } else {
                    self.debug(&q(&[b"selected ", &rel, b" (", how, shown, b")"]));
                    *sel = Some(Pick::File(f));
                }
            }
        }
    }

    /// The selection by the command line's identity, the builtin filters first, then the modules.
    fn by_command(&self, line: &[u8]) -> Option<Pick> {
        let mut sel: Option<Pick> = None;
        for s in run_filters::streams() {
            if s.command.is_empty() || first_match(s.command, line).is_none() {
                continue;
            }
            match &sel {
                None => {
                    self.debug(&q(&[b"selected ", s.name, b" (command match: ", line, b")"]));
                    sel = Some(Pick::Stream(s));
                }
                Some(prev) => {
                    let prev = prev.name();
                    err(&q(&[b"[ctx: shadow warning: ", &prev, b" and ", s.name, b" both claim: ", line, b"]\n"]));
                }
            }
        }
        if self.modules_present() {
            self.claims(&mut sel, b'c', |pat| first_match(pat, line).is_some(), b"command match: ", line);
        }
        sel
    }

    /// A manifest filter declaring default, the first in module order and line order.
    fn declared_default(&self) -> Option<Pick> {
        for (bn, fd) in self.filter_modules() {
            let Ok(m) = discovery::manifest(&q(&[&fd, b"/module"])) else { continue };
            for f in m.filters {
                let rules = self.rules(&bn, &fd, &f.name);
                if rules.default {
                    let label = q(&[&bn, b"/", &f.name]);
                    self.debug(&q(&[b"selected ", &label, b" (default)"]));
                    return Some(Pick::Decl { label, md: fd, program: f.program, args: f.args, rules });
                }
            }
        }
        None
    }

    /// The selection by the stream's signature over its first 40 lines, then the default.
    fn by_signature(&self, clean: &[u8]) -> Option<Pick> {
        let lines: Vec<&[u8]> = clean.split(|&c| c == b'\n').take(40).collect();
        let sample = cmdsub(&lines.join(&b'\n'));
        let mut sel: Option<Pick> = None;
        for s in run_filters::streams() {
            if s.signature.is_empty() {
                continue;
            }
            if let Some(l) = first_match(s.signature, &sample) {
                self.debug(&q(&[b"selected ", s.name, b" (signature match: ", s.signature, b")"]));
                if !l.is_empty() {
                    self.debug(&q(&[b"matched line: ", l]));
                }
                sel = Some(Pick::Stream(s));
                break;
            }
        }
        if self.modules_present() {
            self.claims(&mut sel, b'm', |pat| first_match(pat, &sample).is_some(), b"signature match: ", b"");
        }
        if sel.is_none() {
            sel = self.declared_default();
        }
        if sel.is_none() {
            if let Some(s) = run_filters::fallback() {
                self.debug(&q(&[b"selected ", s.name, b" (default)"]));
                sel = Some(Pick::Stream(s));
            }
        }
        sel
    }
}

/// The capture file: made in the scratch folder, a second handle for the exact copy, its name
/// removed before anything is written into it.
fn capture_file(dir: &[u8], what: &[u8]) -> Option<(File, File)> {
    let (path, w) = ctx_storage::sys::mktemp(&q(&[dir, b"/compact-", what, b"."]))?;
    let r = File::open(path_of(&path)).ok();
    let _ = std::fs::remove_file(path_of(&path));
    Some((w, r?))
}

fn read_all(f: &mut File) -> Vec<u8> {
    let mut b = Vec::new();
    let _ = f.seek(SeekFrom::Start(0)).and_then(|_| f.read_to_end(&mut b));
    b
}

/// The shell's status for a command it cannot start, and the line its subshell writes on the
/// captured stderr.
fn cannot_run(prog: &OsString, e: &std::io::Error) -> (i32, Vec<u8>) {
    let p = os_bytes(prog);
    if e.kind() == std::io::ErrorKind::NotFound {
        return (127, q(&[&p, b": command not found\n"]));
    }
    let why = e.to_string();
    let why = why.split(" (os error").next().unwrap_or_default();
    (126, q(&[&p, b": ", why.as_bytes(), b"\n"]))
}

/// The wrapped command run to its end in the caller's working folder and environment, the given
/// streams its stdout and stderr; its exit code.
fn run_command(cmd: &[OsString], stdout: Stdio, stderr: Stdio, on_fail: &mut dyn FnMut(&[u8])) -> i32 {
    #[cfg(windows)]
    let mut c = match windows_command(cmd, on_fail) {
        Ok(c) => c,
        Err(rc) => return rc,
    };
    #[cfg(not(windows))]
    let mut c = Command::new(&cmd[0]);
    c.args(&cmd[1..]).stdout(stdout).stderr(stderr);
    ctx_storage::entry::child(&mut c);
    match c.spawn() {
        Ok(mut ch) => ch.wait().map(crate::children::status_rc).unwrap_or(2),
        Err(e) => {
            let (rc, line) = cannot_run(&cmd[0], &e);
            on_fail(&line);
            rc
        }
    }
}

/// The wrapped command on Windows: a bare name through PATH and PATHEXT before std's search, so
/// npm, npx and every .cmd shim run; a path by its own first line's rules.
#[cfg(windows)]
fn windows_command(cmd: &[OsString], on_fail: &mut dyn FnMut(&[u8])) -> Result<Command, i32> {
    let p = os_bytes(&cmd[0]);
    if p.iter().any(|&b| b == b'/' || b == b'\\') {
        return match ctx_storage::sys::program(&p) {
            Ok(c) => Ok(c),
            Err(name) => {
                on_fail(&q(&[b"ctx: ", &ctx_storage::sys::missing_interpreter(&p, &name), b"\n"]));
                Err(127)
            }
        };
    }
    match ctx_storage::sys::which(&p) {
        Some(f) => {
            let mut c = Command::new(path_of(&f.path));
            if let Some(root) = &f.root {
                ctx_storage::sys::child_path(&mut c, root);
            }
            Ok(c)
        }
        None => {
            on_fail(&q(&[&p, b": command not found\n"]));
            Err(127)
        }
    }
}

/// The selected filter run as awk -f over the clean text, COMPACT_EXIT the command's status, its
/// stderr discarded, no module tag or folder; its stdout's command substitution value.
fn run_filter(filter: &[u8], clean: &[u8], status: i32) -> Vec<u8> {
    let Some(awk) = ctx_storage::sys::which(b"awk") else { return Vec::new() };
    let mut c = Command::new(path_of(&awk.path));
    if let Some(root) = &awk.root {
        ctx_storage::sys::child_path(&mut c, root);
    }
    c.arg("-v")
        .arg(format!("COMPACT_EXIT={status}"))
        .arg("-f")
        .arg(path_of(filter))
        .env_remove("CTX_MODULE")
        .env_remove("CTX_MODULE_DIR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    ctx_storage::entry::child(&mut c);
    let Ok(ch) = c.spawn() else { return Vec::new() };
    pipe(ch, &q(&[clean, b"\n"]))
}

/// A manifest filter's declared program over the clean text: COMPACT_EXIT in the environment,
/// no module tag or folder, its stderr discarded; its stdout's command substitution value.
fn run_decl(md: &[u8], program: &[u8], args: &[Vec<u8>], clean: &[u8], status: i32) -> Vec<u8> {
    let Ok(mut c) = crate::program::command(md, program, args) else { return Vec::new() };
    c.env("COMPACT_EXIT", status.to_string())
        .env_remove("CTX_MODULE")
        .env_remove("CTX_MODULE_DIR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    ctx_storage::entry::child(&mut c);
    let Ok(ch) = c.spawn() else { return Vec::new() };
    pipe(ch, &q(&[clean, b"\n"]))
}

/// The capture of a child's stdout while its stdin takes one write: a command substitution's
/// value.
fn pipe(mut ch: std::process::Child, input: &[u8]) -> Vec<u8> {
    let feeder = ch.stdin.take().map(|mut i| {
        let input = input.to_vec();
        std::thread::spawn(move || {
            let _ = i.write_all(&input);
        })
    });
    let mut o = Vec::new();
    if let Some(mut s) = ch.stdout.take() {
        let _ = s.read_to_end(&mut o);
    }
    if let Some(t) = feeder {
        let _ = t.join();
    }
    let _ = ch.wait();
    cmdsub(&o)
}

/// The notice scan: (a notice line seen, every line a notice or blank).
fn notice_state(v: &[u8]) -> (bool, bool) {
    let (mut notice, mut other) = (false, false);
    for l in records(v) {
        let t = &l[l.iter().position(|&c| c != b' ' && c != b'\t').unwrap_or(l.len())..];
        if t.starts_with(b"... (") {
            notice = true;
        } else if t.first() == Some(&b'[') && {
            let inner = &t[1..];
            inner.iter().position(|&c| c == b']').is_some_and(|k| {
                let body = &inner[..k];
                [&b"collapsed"[..], b"elided", b"repeated", b"capped", b"COMPACT_DISABLE"].iter().any(|w| ctx_storage::sys::find(body, w).is_some())
            })
        } {
            notice = true;
        } else if !t.is_empty() {
            other = true;
        }
    }
    (notice, !other)
}

pub fn main(argv0: &OsString, args: &[OsString]) -> i32 {
    ctx_storage::sys::ignore_sigpipe();
    let Some(d) = Drawer::of_entry(argv0) else {
        err(b"ctx run: cannot enter the drawer\n");
        return 2;
    };
    let mut filters = q(&[&d.dir, b"/modules/run/filters"]);
    if !is_dir(&filters) && is_dir(b"./.contexture/modules/run/filters") {
        filters = b"./.contexture/modules/run/filters".to_vec();
    }
    let tmp = d.tmp();
    let tmpdir = if is_dir(&q(&[&d.root, b"/.contexture"])) && mkdir_p(&tmp) && is_dir(&tmp) && writable(&tmp) {
        tmp
    } else {
        let t = env_bytes("TMPDIR");
        if t.is_empty() {
            b"/tmp".to_vec()
        } else {
            t
        }
    };
    let mut run = Run { d, filters, tmpdir, stats: false, debug: env_bytes("COMPACT_DEBUG") == b"1", modules: std::cell::OnceCell::new() };
    let mut explicit = Vec::new();
    let mut i = 0;
    while let Some(a) = args.get(i).map(|a| os_bytes(a)) {
        match a.as_slice() {
            b"--help" | b"-h" => {
                out(USAGE);
                return 0;
            }
            b"--diagnose" => {
                run.diagnose();
                return 0;
            }
            b"--stats" => run.stats = true,
            x if x.starts_with(b"--filter=") => explicit = x[9..].to_vec(),
            b"--" => {
                i += 1;
                break;
            }
            x if x.first() == Some(&b'-') => {
                err(&q(&[b"ctx run: unrecognized option: ", x, b"\n"]));
                return 1;
            }
            _ => break,
        }
        i += 1;
    }
    let cmd = &args[i..];
    if env_bytes("COMPACT_DISABLE") == b"1" {
        run.debug(b"bypassed (COMPACT_DISABLE=1)");
        if cmd.is_empty() {
            return pass_stdin();
        }
        return run_command(cmd, Stdio::inherit(), Stdio::inherit(), &mut |l| err(l));
    }
    runner_descriptors();
    let cap = if cmd.is_empty() {
        let Some((mut w, r)) = capture_file(&run.tmpdir, b"stdout") else {
            err(&q(&[b"ctx run: cannot create a capture file in ", &run.tmpdir, b"\n"]));
            return pass_stdin();
        };
        let copied = ctx_storage::sys::stdin_reader().and_then(|mut i| std::io::copy(&mut i, &mut w));
        if let Err(e) = copied {
            err(&q(&[b"ctx run: cannot read stdin: ", e.to_string().split(" (os error").next().unwrap_or_default().as_bytes(), b"\n"]));
            return 1;
        }
        Capture { status: 0, stdout: r, stderr: Vec::new(), merged: false, raw: Vec::new() }
    } else {
        let (Some((ow, or)), Some((ew, mut er))) = (capture_file(&run.tmpdir, b"stdout"), capture_file(&run.tmpdir, b"stderr")) else {
            err(&q(&[b"ctx run: cannot create a capture file in ", &run.tmpdir, b"\n"]));
            return 2;
        };
        let mut ew2 = match ew.try_clone() {
            Ok(f) => f,
            Err(_) => {
                err(&q(&[b"ctx run: cannot create a capture file in ", &run.tmpdir, b"\n"]));
                return 2;
            }
        };
        let status = run_command(cmd, Stdio::from(ow), Stdio::from(ew), &mut |l| {
            let _ = ew2.write_all(l);
        });
        drop(ew2);
        let stderr = cmdsub(&read_all(&mut er));
        Capture { status, stdout: or, stderr, merged: false, raw: Vec::new() }
    };
    compact(&run, cap, cmd, &explicit)
}

/// Descriptors 3 to 8 belong to the runner: one the caller left open reaches neither the wrapped
/// command nor the filter, as the shell's own redirections of them replaced it.
#[cfg(unix)]
fn runner_descriptors() {
    extern "C" {
        fn fcntl(fd: std::os::raw::c_int, cmd: std::os::raw::c_int, ...) -> std::os::raw::c_int;
    }
    const F_SETFD: std::os::raw::c_int = 2;
    const FD_CLOEXEC: std::os::raw::c_int = 1;
    for fd in 3..=8 {
        // SAFETY: sets the close on exec flag of a descriptor this process holds or answers EBADF
        unsafe {
            fcntl(fd, F_SETFD, FD_CLOEXEC);
        }
    }
}

#[cfg(not(unix))]
fn runner_descriptors() {}

/// cat: stdin passed to stdout; rc 1 with the read error when stdin cannot be read.
fn pass_stdin() -> i32 {
    let mut b = Vec::new();
    match ctx_storage::sys::stdin_reader().and_then(|mut i| i.read_to_end(&mut b)) {
        Ok(_) => {
            out(&b);
            0
        }
        Err(e) => {
            out(&b);
            err(&q(&[b"ctx run: cannot read stdin: ", e.to_string().split(" (os error").next().unwrap_or_default().as_bytes(), b"\n"]));
            1
        }
    }
}

fn compact(run: &Run, mut cap: Capture, cmd: &[OsString], explicit: &[u8]) -> i32 {
    let status = cap.status;
    let bytes = read_all(&mut cap.stdout);
    let head = &bytes[..bytes.len().min(8000)];
    let emit_stderr = |cap: &Capture, head_empty: bool| {
        if cap.stderr.is_empty() {
            return;
        }
        let lines = cap.stderr.iter().filter(|&&c| c == b'\n').count() + 1;
        if status != 0 || head_empty || lines <= 10 {
            err(&q(&[&cap.stderr, b"\n"]));
            return;
        }
        err(format!("[ctx: stderr capped: showing the last 10 of {lines} lines; COMPACT_DISABLE=1 for the full stream]\n").as_bytes());
        let all: Vec<&[u8]> = cap.stderr.split(|&c| c == b'\n').collect();
        err(&q(&[&all[all.len() - 10..].join(&b'\n'), b"\n"]));
    };
    let emit_raw = |cap: &mut Capture| {
        if cap.merged {
            out(&q(&[&cap.raw, b"\n"]));
        } else {
            out_raw(&read_all(&mut cap.stdout));
        }
    };
    if head.is_empty() && cap.stderr.is_empty() {
        return status;
    }
    let head_empty = head.is_empty();
    if head.contains(&0) {
        out_raw(&bytes);
        if run.stats {
            err(b"[ctx: binary stream passed through unchanged]\n");
        }
        run.debug(b"binary stream passed through unchanged");
        emit_stderr(&cap, head_empty);
        return status;
    }
    cap.raw = cmdsub(&bytes);
    let mut clean = if cap.raw.contains(&0x1b) { cmdsub(&strip_ansi(&cap.raw)) } else { cap.raw.clone() };
    let selected = if !explicit.is_empty() {
        match run.locate(explicit) {
            Some(f) => {
                run.debug(&q(&[b"selected ", &f.name(), b" (explicit)"]));
                Some(f)
            }
            None => {
                err(&q(&[b"ctx run: filter not found: ", explicit, b" in ", &run.filters, b"\n"]));
                if !head_empty {
                    emit_raw(&mut cap);
                }
                emit_stderr(&cap, head_empty);
                return status;
            }
        }
    } else {
        let by_cmd = if cmd.is_empty() {
            None
        } else {
            let mut line = basename(&os_bytes(&cmd[0]));
            for a in &cmd[1..] {
                line.push(b' ');
                line.extend_from_slice(&os_bytes(a));
            }
            run.by_command(&line)
        };
        by_cmd.or_else(|| run.by_signature(&clean))
    };
    if selected.as_ref().is_some_and(|f| f.merged()) {
        if !cap.stderr.is_empty() {
            cap.merged = true;
            cap.raw = if cap.raw.is_empty() { cap.stderr.clone() } else { cmdsub(&q(&[&cap.raw, b"\n", &cap.stderr])) };
            cap.stderr.clear();
            clean = if cap.raw.contains(&0x1b) { cmdsub(&strip_ansi(&cap.raw)) } else { cap.raw.clone() };
        }
    }
    let Some(filter) = selected else {
        if !head_empty {
            emit_raw(&mut cap);
        }
        emit_stderr(&cap, head_empty);
        return status;
    };
    if !cap.merged && head_empty {
        emit_stderr(&cap, head_empty);
        return status;
    }
    let filtered = filter.run(&clean, status);
    let raw_bytes = cap.raw.len() + 1;
    let clean_bytes = clean.len() + 1;
    let out_bytes = filtered.len() + 1;
    let name = filter.name();
    let (has_notice, notice_only) = notice_state(&filtered);
    let format_only = filter.format_only();
    let stat = |line: String| {
        if run.stats {
            err(&q(&[b"[ctx: ", &name, line.as_bytes(), b"]\n"]));
        }
    };
    let emit_filtered = |cap: &mut Capture| {
        if filtered == cap.raw {
            emit_raw(cap);
        } else {
            out(&q(&[&filtered, b"\n"]));
        }
    };
    if filtered.is_empty() {
        emit_raw(&mut cap);
        stat(format!(" (fail-safe passthrough: {raw_bytes} bytes)"));
    } else if notice_only {
        emit_filtered(&mut cap);
        stat(" (notice-only output passed through)".to_string());
    } else if out_bytes > raw_bytes {
        emit_raw(&mut cap);
        stat(format!(" (fail-safe passthrough: {raw_bytes} bytes)"));
    } else if out_bytes < clean_bytes && !has_notice && !format_only {
        emit_raw(&mut cap);
        stat(format!(" (recovery fallback: {clean_bytes} -> {out_bytes} bytes, no notice)"));
    } else {
        emit_filtered(&mut cap);
        let pct = (raw_bytes - out_bytes) * 100 / raw_bytes;
        stat(format!(", {raw_bytes} -> {out_bytes} bytes ({pct}% reduction)"));
    }
    emit_stderr(&cap, head_empty);
    status
}

#[cfg(test)]
mod tests {
    use super::{basename, cmdsub, notice_state, strip_ansi};

    #[test]
    fn values_read_as_the_shell_held_them() {
        assert_eq!(cmdsub(b"a\0b\n\n"), b"ab");
        assert_eq!(strip_ansi(b"\x1b[1;31mred\x1b[0m \x1b[12 x\x1b[K"), b"red \x1b[12 x");
        assert_eq!(basename(b"/usr/bin/git"), b"git");
        assert_eq!(basename(b"a/"), b"a");
        assert_eq!(basename(b"//"), b"/");
        assert_eq!(basename(b""), b"");
        assert_eq!(basename(b"-x"), b"");
        assert_eq!(notice_state(b"  ... (3 lines elided)\n"), (true, true));
        assert_eq!(notice_state(b"[x collapsed y]\ndata"), (true, false));
        assert_eq!(notice_state(b"[collapsed]x]\n\t\n"), (true, true));
        assert_eq!(notice_state(b"[no notice]"), (false, false));
        assert_eq!(notice_state(b"[elided"), (false, false));
    }
}
