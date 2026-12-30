//! The run engine (ctx run): a command run with its stdout and stderr captured into files of the
//! drawer's scratch whose names are removed before it runs, in the caller's working folder, or a
//! piped stream captured the same way; a stream holding a NUL in its first 8000 bytes passed
//! through; ANSI escapes stripped before the selection; a filter selected (an explicit one, the
//! filter rules' command patterns over the command line, the rules' signatures over the first 40
//! lines, the default; the run module's builtin filters first, then the other modules by name)
//! and answered in process when the binary carries it, else run as its declared program with
//! COMPACT_EXIT; the fail safe, notice only, and recovery guards; --stats; the stderr cap; the
//! command's exit status. The wrapped command starts in a process group of its own (a job on
//! Windows), noted in the run's scratch folder while it runs, except that a run holding the
//! terminal keeps the caller's group so a command reading the terminal is not stopped; a declared
//! filter child always starts in a group of its own, noted the same way. A hangup, interrupt, or
//! termination of the runner stops the running child (its group, or the wrapped child alone in the
//! terminal case) and removes the scratch before the run exits 129, 130, or 143. Every value the
//! shell held in a command substitution reads as one: its NUL bytes dropped and its trailing
//! newlines removed.

use std::ffi::OsString;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::process::{Command, Stdio};

use ctx_storage::sys::{
    env_bytes, is_dir, is_file, mkdir_p, os_bytes, path_of, q, remove_scratch, shell_pwd, writable,
};

use crate::discovery;
use crate::ere::Ere;
use crate::filter_rules;
use crate::listing::{filter_modules, module_dir, Drawer};
use crate::run_filters;
use crate::stream::Output;

const USAGE: &[u8] = b"usage: ctx run [--filter=NAME] [--stats] [--diagnose] [cmd [args...]]\n       ctx run config <load|get|set|unset|schema> [args...]\nenv: COMPACT_DISABLE=1 bypasses compaction; COMPACT_DEBUG=1 reports the selection\n";

/// Bytes on stdout as the shell's printf wrote a filtered output: a broken pipe ends the run by
/// SIGPIPE unless the caller ignored or blocked it; any other refused write is passed over.
fn out(b: &[u8], sink: &mut Output) {
    if b.is_empty() {
        return;
    }
    sink.out(b);
}

/// Bytes on stdout as the shell's `cat <&7 || :` passed the raw stream: a refused write, a
/// broken pipe included, ends the copy and never the run, which still writes the command's
/// stderr and answers its exit code.
fn out_raw(b: &[u8], sink: &mut Output) {
    sink.out_quiet(b);
}

fn err(b: &[u8], sink: &mut Output) {
    sink.err(b);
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

/// $0 ~ ENVIRON["COMPACT_PAT"] over the value's lines: the first matching line, none when no line
/// matches or the pattern is one awk refuses.
fn first_match<'a>(pat: &[u8], v: &'a [u8]) -> Option<&'a [u8]> {
    let e = Ere::new(pat)?;
    records(v).find(|l| e.is_match(l))
}

/// The selected filter: one the binary carries, or a manifest filter's declared program with its
/// rules.
enum Pick {
    Stream(&'static run_filters::Stream),
    Decl {
        label: Vec<u8>,
        md: Vec<u8>,
        program: Vec<u8>,
        args: Vec<Vec<u8>>,
        rules: filter_rules::Rules,
    },
}

impl Pick {
    fn name(&self) -> Vec<u8> {
        match self {
            Pick::Stream(s) => s.name.to_vec(),
            Pick::Decl { label, .. } => label.clone(),
        }
    }

    fn format_only(&self) -> bool {
        match self {
            Pick::Stream(s) => s.format_only,
            Pick::Decl { rules, .. } => rules.format_only,
        }
    }

    /// The filter's identity in run.filter-prefer: `<module>/<filter>`, the run module's own
    /// filters under run.
    fn identity(&self) -> Vec<u8> {
        match self {
            Pick::Stream(s) => q(&[b"run/", s.name.strip_suffix(b".awk").unwrap_or(s.name)]),
            Pick::Decl { label, .. } => label.clone(),
        }
    }

    fn merged(&self) -> bool {
        match self {
            Pick::Stream(_) => false,
            Pick::Decl { rules, .. } => rules.merged,
        }
    }

    fn run(&self, clean: &[u8], status: i32, note: &[u8]) -> Vec<u8> {
        match self {
            Pick::Stream(s) => (s.reduce)(clean),
            Pick::Decl {
                md, program, args, ..
            } => run_decl(md, program, args, clean, status, note),
        }
    }
}

struct Run {
    d: Option<Drawer>,
    tmpdir: Vec<u8>,
    stats: bool,
    debug: bool,
    /// run.filter-prefer, each a <module>/<filter> identity in the order the user ranked them
    prefer: Vec<Vec<u8>>,
    /// the run's note folder: the wrapped child's or filter child's group noted there while it
    /// runs, so the traps stop it and a killed run leaves the group for the dead root sweep
    note: Vec<u8>,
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
                let Some(d) = self.d.as_ref() else {
                    return Vec::new();
                };
                let r = d.reserved();
                filter_modules(d, &r)
                    .into_iter()
                    .filter_map(|n| module_dir(d, &n).map(|fd| (n, fd)))
                    .collect()
            })
            .clone()
    }

    fn modules_present(&self) -> bool {
        self.d
            .as_ref()
            .is_some_and(|d| is_dir(&d.modules_root()) || is_dir(&d.extension_root()))
    }

    fn diagnose(&self, sink: &mut Output) {
        let mut o = q(&[
            b"ctx run: runner compaction diagnostics\n  workspace root:  ",
            self.d
                .as_ref()
                .map_or(b"(none)".as_slice(), |d| d.root.as_slice()),
            b"\n",
        ]);
        let w: &[u8] = if writable(&self.tmpdir) {
            b"writable"
        } else {
            b"not writable"
        };
        o.extend_from_slice(&q(&[
            b"  temp directory:  ",
            &self.tmpdir,
            b" (",
            w,
            b")\n  capture mode:    anonymous (names removed before the command)\n",
        ]));
        let or0 = |n: &str| {
            let v = env_bytes(n);
            if v.is_empty() {
                b"0".to_vec()
            } else {
                v
            }
        };
        o.extend_from_slice(&q(&[
            b"  bypass config:   COMPACT_DISABLE=",
            &or0("COMPACT_DISABLE"),
            b" COMPACT_DEBUG=",
            &or0("COMPACT_DEBUG"),
            b"\n",
        ]));
        let bf: Vec<u8> = run_filters::streams()
            .iter()
            .flat_map(|s| q(&[b" ", s.name.strip_suffix(b".awk").unwrap_or(s.name)]))
            .collect();
        o.extend_from_slice(&q(&[
            b"  builtin filters:",
            if bf.is_empty() { b" (none)" } else { &bf },
            b"\n",
        ]));
        let mut count = 0;
        for (bn, fd) in self.filter_modules() {
            if let Ok(m) = discovery::manifest(&q(&[&fd, b"/module"])) {
                if !m.filters.is_empty() {
                    let list: Vec<u8> =
                        m.filters.iter().flat_map(|f| q(&[b" ", &f.name])).collect();
                    count += m.filters.len();
                    o.extend_from_slice(&q(&[b"  module filters (", &bn, b"):", &list, b"\n"]));
                }
            }
        }
        if count == 0 {
            o.extend_from_slice(b"  module filters:  (none)\n");
        }
        out(&o, sink);
    }

    fn debug(&self, line: &[u8], sink: &mut Output) {
        if self.debug {
            err(&q(&[b"[ctx: debug: ", line, b"]\n"]), sink);
        }
    }

    /// A manifest filter's rules file, or empty rules when it has none.
    fn rules(&self, bn: &[u8], fd: &[u8], name: &[u8], sink: &mut Output) -> filter_rules::Rules {
        let file = q(&[fd, b"/filter-rules/", name]);
        if !is_file(&file) {
            return filter_rules::Rules::default();
        }
        match filter_rules::read(&file) {
            Ok(r) => r,
            Err(e) => {
                err(
                    &q(&[
                        b"ctx: filter ",
                        bn,
                        b"/",
                        name,
                        b": ",
                        &e,
                        b"; the filter claims nothing",
                    ]),
                    sink,
                );
                filter_rules::Rules::default()
            }
        }
    }

    /// locate_filter: an explicit name over the binary's builtin filters first, then the modules.
    fn locate(&self, name: &[u8], sink: &mut Output) -> Option<Pick> {
        if let Some(s) = run_filters::find(name) {
            return Some(Pick::Stream(s));
        }
        for (bn, fd) in self.filter_modules() {
            let Ok(m) = discovery::manifest(&q(&[&fd, b"/module"])) else {
                continue;
            };
            if let Some(f) = m.filters.into_iter().find(|f| f.name == name) {
                let rules = self.rules(&bn, &fd, &f.name, sink);
                let label = q(&[&bn, b"/", name]);
                return Some(Pick::Decl {
                    label,
                    md: fd,
                    program: f.program,
                    args: f.args,
                    rules,
                });
            }
        }
        None
    }

    /// One kind's claimants in discovery order, each with the pattern it claimed by: the builtin
    /// filters first, then the workspace modules and the extension modules by name.
    fn candidates(
        &self,
        kind: u8,
        hit: impl Fn(&[u8]) -> bool,
        sink: &mut Output,
    ) -> Vec<(Pick, Vec<u8>)> {
        let mut out: Vec<(Pick, Vec<u8>)> = Vec::new();
        for s in run_filters::streams() {
            let pattern = if kind == b'c' { s.command } else { s.signature };
            if !pattern.is_empty() && hit(pattern) {
                out.push((Pick::Stream(s), pattern.to_vec()));
            }
        }
        if self.modules_present() {
            for (bn, fd) in self.filter_modules() {
                let Ok(m) = discovery::manifest(&q(&[&fd, b"/module"])) else {
                    continue;
                };
                for f in m.filters {
                    let rules = self.rules(&bn, &fd, &f.name, sink);
                    let pattern = if kind == b'c' {
                        rules.command.clone()
                    } else {
                        rules.signature.clone()
                    };
                    if pattern.is_empty() || !hit(&pattern) {
                        continue;
                    }
                    let label = q(&[&bn, b"/", &f.name]);
                    out.push((
                        Pick::Decl {
                            label,
                            md: fd.clone(),
                            program: f.program,
                            args: f.args,
                            rules,
                        },
                        pattern,
                    ));
                }
            }
        }
        out
    }

    /// The filter that serves: run.filter-prefer's first listed claimant silently, else the first
    /// by order with one warning per other claimant naming both and the setting.
    fn settle(
        &self,
        mut picks: Vec<(Pick, Vec<u8>)>,
        how: &[u8],
        sink: &mut Output,
    ) -> Option<Pick> {
        if picks.is_empty() {
            return None;
        }
        let chosen = self
            .prefer
            .iter()
            .find_map(|want| picks.iter().position(|(p, _)| p.identity() == *want));
        let idx = chosen.unwrap_or(0);
        if chosen.is_none() {
            let first = picks[idx].0.identity();
            for (i, (p, shown)) in picks.iter().enumerate() {
                if i == idx {
                    continue;
                }
                err(
                    &q(&[
                        b"[ctx: filter clash: ",
                        &first,
                        b" and ",
                        &p.identity(),
                        b" both claim: ",
                        shown,
                        b"; ",
                        &first,
                        b" serves, and run.filter-prefer settles it]\n",
                    ]),
                    sink,
                );
            }
        }
        let (pick, shown) = picks.remove(idx);
        if chosen.is_some() {
            self.debug(
                &q(&[b"selected ", &pick.name(), b" (run.filter-prefer)"]),
                sink,
            );
        } else {
            self.debug(
                &q(&[b"selected ", &pick.name(), b" (", how, &shown, b")"]),
                sink,
            );
        }
        Some(pick)
    }

    /// The selection by the command line's identity, the builtin filters first, then the modules.
    fn by_command(&self, line: &[u8], sink: &mut Output) -> Option<Pick> {
        let mut picks = self.candidates(b'c', |pat| first_match(pat, line).is_some(), sink);
        for (_, shown) in &mut picks {
            *shown = line.to_vec();
        }
        self.settle(picks, b"command match: ", sink)
    }

    /// A manifest filter declaring default, the first in module order and line order.
    fn declared_default(&self, sink: &mut Output) -> Option<Pick> {
        for (bn, fd) in self.filter_modules() {
            let Ok(m) = discovery::manifest(&q(&[&fd, b"/module"])) else {
                continue;
            };
            for f in m.filters {
                let rules = self.rules(&bn, &fd, &f.name, sink);
                if rules.default {
                    let label = q(&[&bn, b"/", &f.name]);
                    self.debug(&q(&[b"selected ", &label, b" (default)"]), sink);
                    return Some(Pick::Decl {
                        label,
                        md: fd,
                        program: f.program,
                        args: f.args,
                        rules,
                    });
                }
            }
        }
        None
    }

    /// The selection by the stream's signature over its first 40 lines, then the default.
    fn by_signature(&self, clean: &[u8], sink: &mut Output) -> Option<Pick> {
        let lines: Vec<&[u8]> = clean.split(|&c| c == b'\n').take(40).collect();
        let sample = cmdsub(&lines.join(&b'\n'));
        let mut sel = self.settle(
            self.candidates(b'm', |pat| first_match(pat, &sample).is_some(), sink),
            b"signature match: ",
            sink,
        );
        if sel.is_none() {
            sel = self.declared_default(sink);
        }
        if sel.is_none() {
            if let Some(s) = run_filters::fallback() {
                self.debug(&q(&[b"selected ", s.name, b" (default)"]), sink);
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
    let _ = f
        .seek(SeekFrom::Start(0))
        .and_then(|_| f.read_to_end(&mut b));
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
/// streams its stdout and stderr; its exit code. It starts in a process group (a job on Windows)
/// of its own, noted under the run's scratch, so a signal to the runner stops it with the run; a
/// run holding the terminal keeps the caller's group, so a command reading the terminal is not
/// stopped and the signal to the runner alone stops the child by pid.
fn run_command(
    cmd: &[OsString],
    stdout: Stdio,
    stderr: Stdio,
    note: &[u8],
    on_fail: &mut dyn FnMut(&[u8]),
) -> i32 {
    #[cfg(windows)]
    let mut c = match windows_command(cmd, on_fail) {
        Ok(c) => c,
        Err(rc) => return rc,
    };
    #[cfg(not(windows))]
    let mut c = Command::new(&cmd[0]);
    c.args(&cmd[1..]).stdout(stdout).stderr(stderr);
    match crate::children::bounded_foreground(&mut c, note) {
        Ok(crate::children::End::Rc(rc)) => rc,
        // no bound means the wait is never cut short; 2 stands if that ever changes
        Ok(crate::children::End::Over) => 2,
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
                on_fail(&q(&[
                    b"ctx: ",
                    &ctx_storage::sys::missing_interpreter(&p, &name),
                    b"\n",
                ]));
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

/// A manifest filter's declared program over the clean text: COMPACT_EXIT in the environment,
/// no module tag or folder, its stderr discarded; its stdout's command substitution value. It
/// starts in a process group (a job on Windows) of its own, noted under the run's scratch, so a
/// signal to the runner stops it with the run.
fn run_decl(
    md: &[u8],
    program: &[u8],
    args: &[Vec<u8>],
    clean: &[u8],
    status: i32,
    note: &[u8],
) -> Vec<u8> {
    let Ok(mut c) = crate::program::command(md, program, args) else {
        return Vec::new();
    };
    c.env("COMPACT_EXIT", status.to_string())
        .env_remove("CTX_MODULE")
        .env_remove("CTX_MODULE_DIR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let Ok(ch) = crate::children::piped(&mut c, note) else {
        return Vec::new();
    };
    let out = pipe(ch, &q(&[clean, b"\n"]));
    crate::children::piped_end(note);
    out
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
        let t = &l[l
            .iter()
            .position(|&c| c != b' ' && c != b'\t')
            .unwrap_or(l.len())..];
        if t.starts_with(b"... (")
            || (t.first() == Some(&b'[') && {
                let inner = &t[1..];
                inner.iter().position(|&c| c == b']').is_some_and(|k| {
                    let body = &inner[..k];
                    [
                        &b"collapsed"[..],
                        b"elided",
                        b"repeated",
                        b"capped",
                        b"COMPACT_DISABLE",
                    ]
                    .iter()
                    .any(|w| ctx_storage::sys::find(body, w).is_some())
                })
            })
        {
            notice = true;
        } else if !t.is_empty() {
            other = true;
        }
    }
    (notice, !other)
}

/// run.filter-prefer through the configuration owner's reader: each entry a <module>/<filter>.
fn preferred(d: &Drawer, sink: &mut Output) -> Result<Vec<Vec<u8>>, i32> {
    let v = match ctx_storage::conf::get_file(&q(&[&d.dir, b"/config"]), b"run.filter-prefer") {
        Ok(Some(v)) if !v.is_empty() => v,
        Ok(_) => return Ok(Vec::new()),
        Err(l) => {
            err(&l, sink);
            return Err(2);
        }
    };
    let mut out = Vec::new();
    for t in v
        .split(|&c| c == b' ' || c == b'\t')
        .filter(|t| !t.is_empty())
    {
        let slash = t.iter().position(|&c| c == b'/');
        if slash.is_none_or(|i| i == 0 || i + 1 == t.len())
            || t.iter().filter(|&&c| c == b'/').count() != 1
            || t.iter().any(|&c| c < 32 || c == 127)
        {
            err(
                &q(&[
                    b"ctx run: run.filter-prefer takes a space separated list of <module>/<filter>: '",
                    t,
                    b"' is malformed\n",
                ]),
                sink,
            );
            return Err(1);
        }
        out.push(t.to_vec());
    }
    Ok(out)
}

/// The runner's scratch when the drawer cannot hold one: the caller's TMPDIR, else the system's.
fn tmpdir_env() -> Vec<u8> {
    let t = env_bytes("TMPDIR");
    if t.is_empty() {
        b"/tmp".to_vec()
    } else {
        t
    }
}

pub fn main(
    d: Option<&Drawer>,
    app: Option<&crate::inputs::App>,
    args: &[OsString],
    sink: &mut Output,
) -> i32 {
    ctx_storage::sys::ignore_sigpipe();
    let a: Vec<Vec<u8>> = args.iter().map(|s| os_bytes(s)).collect();
    if a.first().is_some_and(|f| f == b"config") {
        let (Some(_d), Some(app)) = (d, app) else {
            let no = ctx_storage::drawer::LookupError::NoDrawer {
                cwd: shell_pwd(),
                ceilings: ctx_storage::drawer::ceilings(),
            };
            err(&q(&[&no.line(), b"\n"]), sink);
            return 1;
        };
        let inputs = crate::inputs::gather(app);
        return crate::config::assembly::owner_at(
            &inputs,
            b"run",
            b"ctx run config",
            b"",
            &a[1..],
            sink,
        );
    }
    let tmpdir = match d {
        Some(d) => {
            let tmp = d.tmp();
            if is_dir(&q(&[&d.root, b"/.contexture"]))
                && mkdir_p(&tmp)
                && is_dir(&tmp)
                && writable(&tmp)
            {
                tmp
            } else {
                tmpdir_env()
            }
        }
        None => tmpdir_env(),
    };
    let mut run = Run {
        d: d.cloned(),
        tmpdir,
        stats: false,
        debug: env_bytes("COMPACT_DEBUG") == b"1",
        prefer: Vec::new(),
        note: Vec::new(),
        modules: std::cell::OnceCell::new(),
    };
    let mut explicit = Vec::new();
    let mut i = 0;
    while let Some(a) = args.get(i).map(|a| os_bytes(a)) {
        match a.as_slice() {
            b"--help" | b"-h" => {
                out(USAGE, sink);
                return 0;
            }
            b"--diagnose" => {
                run.diagnose(sink);
                return 0;
            }
            b"--stats" => run.stats = true,
            x if x.starts_with(b"--filter=") => {
                if x.len() == 9 {
                    err(
                        b"ctx run: --filter= needs a filter name (ctx run --filter=<name>)\n",
                        sink,
                    );
                    return 1;
                }
                explicit = x[9..].to_vec();
            }
            b"--" => {
                i += 1;
                break;
            }
            x if x.first() == Some(&b'-') => {
                err(&q(&[b"ctx run: unrecognized option: ", x, b"\n"]), sink);
                return 1;
            }
            _ => break,
        }
        i += 1;
    }
    let cmd = &args[i..];
    // the note folder holds the running child's group id while it runs, so a signal stops the
    // group and a killed run leaves it for the dead root sweep; a drawer that cannot hold the
    // note still gets the traps, only the sweep's note is lost
    let note = q(&[
        &run.tmpdir,
        b"/verb.",
        std::process::id().to_string().as_bytes(),
        b".run",
    ]);
    let noted = mkdir_p(&note);
    if noted {
        crate::children::hold(&note);
    }
    run.note = note;
    crate::children::arm();
    let rc = execute(&mut run, cmd, &explicit, sink);
    if noted {
        remove_scratch(&run.note);
        crate::children::release(&run.note);
    }
    rc
}

/// The run after its arguments: the bypass, the wrapped command's capture, then its filter.
fn execute(run: &mut Run, cmd: &[OsString], explicit: &[u8], sink: &mut Output) -> i32 {
    if env_bytes("COMPACT_DISABLE") == b"1" {
        run.debug(b"bypassed (COMPACT_DISABLE=1)", sink);
        if cmd.is_empty() {
            return pass_stdin(sink);
        }
        return run_command(
            cmd,
            Stdio::inherit(),
            Stdio::inherit(),
            &run.note,
            &mut |l| err(l, sink),
        );
    }
    run.prefer = match run
        .d
        .as_ref()
        .map_or(Ok(Vec::new()), |d| preferred(d, sink))
    {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    runner_descriptors();
    let cap = if cmd.is_empty() {
        let Some((mut w, r)) = capture_file(&run.tmpdir, b"stdout") else {
            err(
                &q(&[
                    b"ctx run: cannot create a capture file in ",
                    &run.tmpdir,
                    b"\n",
                ]),
                sink,
            );
            return pass_stdin(sink);
        };
        let copied =
            ctx_storage::sys::stdin_reader().and_then(|mut i| std::io::copy(&mut i, &mut w));
        if let Err(e) = copied {
            err(
                &q(&[
                    b"ctx run: cannot read stdin: ",
                    e.to_string()
                        .split(" (os error")
                        .next()
                        .unwrap_or_default()
                        .as_bytes(),
                    b"\n",
                ]),
                sink,
            );
            return 1;
        }
        Capture {
            status: 0,
            stdout: r,
            stderr: Vec::new(),
            merged: false,
            raw: Vec::new(),
        }
    } else {
        let (Some((ow, or)), Some((ew, mut er))) = (
            capture_file(&run.tmpdir, b"stdout"),
            capture_file(&run.tmpdir, b"stderr"),
        ) else {
            err(
                &q(&[
                    b"ctx run: cannot create a capture file in ",
                    &run.tmpdir,
                    b"\n",
                ]),
                sink,
            );
            return 2;
        };
        let mut ew2 = match ew.try_clone() {
            Ok(f) => f,
            Err(_) => {
                err(
                    &q(&[
                        b"ctx run: cannot create a capture file in ",
                        &run.tmpdir,
                        b"\n",
                    ]),
                    sink,
                );
                return 2;
            }
        };
        let status = run_command(cmd, Stdio::from(ow), Stdio::from(ew), &run.note, &mut |l| {
            let _ = ew2.write_all(l);
        });
        drop(ew2);
        let stderr = cmdsub(&read_all(&mut er));
        Capture {
            status,
            stdout: or,
            stderr,
            merged: false,
            raw: Vec::new(),
        }
    };
    compact(run, cap, cmd, explicit, sink)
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
fn pass_stdin(sink: &mut Output) -> i32 {
    let mut b = Vec::new();
    match ctx_storage::sys::stdin_reader().and_then(|mut i| i.read_to_end(&mut b)) {
        Ok(_) => {
            out(&b, sink);
            0
        }
        Err(e) => {
            out(&b, sink);
            err(
                &q(&[
                    b"ctx run: cannot read stdin: ",
                    e.to_string()
                        .split(" (os error")
                        .next()
                        .unwrap_or_default()
                        .as_bytes(),
                    b"\n",
                ]),
                sink,
            );
            1
        }
    }
}

fn compact(
    run: &Run,
    mut cap: Capture,
    cmd: &[OsString],
    explicit: &[u8],
    sink: &mut Output,
) -> i32 {
    let status = cap.status;
    let bytes = read_all(&mut cap.stdout);
    let head = &bytes[..bytes.len().min(8000)];
    let emit_stderr = |cap: &Capture, head_empty: bool, sink: &mut Output| {
        if cap.stderr.is_empty() {
            return;
        }
        let lines = cap.stderr.iter().filter(|&&c| c == b'\n').count() + 1;
        if status != 0 || head_empty || lines <= 10 {
            err(&q(&[&cap.stderr, b"\n"]), sink);
            return;
        }
        err(format!("[ctx: stderr capped: showing the last 10 of {lines} lines; COMPACT_DISABLE=1 for the full stream]\n").as_bytes(), sink);
        let all: Vec<&[u8]> = cap.stderr.split(|&c| c == b'\n').collect();
        err(&q(&[&all[all.len() - 10..].join(&b'\n'), b"\n"]), sink);
    };
    let emit_raw = |cap: &mut Capture, sink: &mut Output| {
        if cap.merged {
            out(&q(&[&cap.raw, b"\n"]), sink);
        } else {
            out_raw(&read_all(&mut cap.stdout), sink);
        }
    };
    if head.is_empty() && cap.stderr.is_empty() {
        return status;
    }
    let head_empty = head.is_empty();
    if head.contains(&0) {
        out_raw(&bytes, sink);
        if run.stats {
            err(b"[ctx: binary stream passed through unchanged]\n", sink);
        }
        run.debug(b"binary stream passed through unchanged", sink);
        emit_stderr(&cap, head_empty, sink);
        return status;
    }
    cap.raw = cmdsub(&bytes);
    let mut clean = if cap.raw.contains(&0x1b) {
        cmdsub(&strip_ansi(&cap.raw))
    } else {
        cap.raw.clone()
    };
    let selected = if !explicit.is_empty() {
        match run.locate(explicit, sink) {
            Some(f) => {
                run.debug(&q(&[b"selected ", &f.name(), b" (explicit)"]), sink);
                Some(f)
            }
            None => {
                err(&q(&[b"ctx run: filter not found: ", explicit, b"\n"]), sink);
                if !head_empty {
                    emit_raw(&mut cap, sink);
                }
                emit_stderr(&cap, head_empty, sink);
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
            run.by_command(&line, sink)
        };
        by_cmd.or_else(|| run.by_signature(&clean, sink))
    };
    if selected.as_ref().is_some_and(|f| f.merged()) && !cap.stderr.is_empty() {
        cap.merged = true;
        cap.raw = if cap.raw.is_empty() {
            cap.stderr.clone()
        } else {
            cmdsub(&q(&[&cap.raw, b"\n", &cap.stderr]))
        };
        cap.stderr.clear();
        clean = if cap.raw.contains(&0x1b) {
            cmdsub(&strip_ansi(&cap.raw))
        } else {
            cap.raw.clone()
        };
    }
    let Some(filter) = selected else {
        if !head_empty {
            emit_raw(&mut cap, sink);
        }
        emit_stderr(&cap, head_empty, sink);
        return status;
    };
    if !cap.merged && head_empty {
        emit_stderr(&cap, head_empty, sink);
        return status;
    }
    let filtered = filter.run(&clean, status, &run.note);
    let raw_bytes = cap.raw.len() + 1;
    let clean_bytes = clean.len() + 1;
    let out_bytes = filtered.len() + 1;
    let name = filter.name();
    let (has_notice, notice_only) = notice_state(&filtered);
    let format_only = filter.format_only();
    let stat = |line: String, sink: &mut Output| {
        if run.stats {
            err(&q(&[b"[ctx: ", &name, line.as_bytes(), b"]\n"]), sink);
        }
    };
    let emit_filtered = |cap: &mut Capture, sink: &mut Output| {
        if filtered == cap.raw {
            emit_raw(cap, sink);
        } else {
            out(&q(&[&filtered, b"\n"]), sink);
        }
    };
    if filtered.is_empty() {
        emit_raw(&mut cap, sink);
        stat(format!(" (fail-safe passthrough: {raw_bytes} bytes)"), sink);
    } else if notice_only {
        emit_filtered(&mut cap, sink);
        stat(" (notice-only output passed through)".to_string(), sink);
    } else if out_bytes > raw_bytes {
        emit_raw(&mut cap, sink);
        stat(format!(" (fail-safe passthrough: {raw_bytes} bytes)"), sink);
    } else if out_bytes < clean_bytes && !has_notice && !format_only {
        emit_raw(&mut cap, sink);
        stat(
            format!(" (recovery fallback: {clean_bytes} -> {out_bytes} bytes, no notice)"),
            sink,
        );
    } else {
        emit_filtered(&mut cap, sink);
        let pct = (raw_bytes - out_bytes) * 100 / raw_bytes;
        stat(
            format!(", {raw_bytes} -> {out_bytes} bytes ({pct}% reduction)"),
            sink,
        );
    }
    emit_stderr(&cap, head_empty, sink);
    status
}

#[cfg(test)]
mod tests {
    use super::{basename, cmdsub, notice_state, strip_ansi};

    #[test]
    fn values_read_as_the_shell_held_them() {
        assert_eq!(cmdsub(b"a\0b\n\n"), b"ab");
        assert_eq!(
            strip_ansi(b"\x1b[1;31mred\x1b[0m \x1b[12 x\x1b[K"),
            b"red \x1b[12 x"
        );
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
