//! The search fan out (ctx search): every listed module that carries a verb named search, in
//! discovery order, run as a bounded child with the dispatch exports, its own scratch root, no
//! stdin, and CTX_SEARCH_FANOUT=1, the query and the shared flags alone; each answer checked
//! before it is trusted (the flattener, then its total, rows, and every row's shared fields)
//! and grouped by module, no ranking across them; the module's declared search command, as
//! dispatch reads it, runs a builtin's own verb through the binary and any other module's
//! declared program, a module with no such declaration falling back to the shell's
//! scripts/search launch; ctx search --modes through the storage core's resolver; ctx search
//! config through the configuration owner. Exit codes: 0 every searched module answered, 1 a
//! bad argument, 2 a module failed.

use std::ffi::OsString;
use std::process::{Command, Stdio};
use std::time::Duration;

use ctx_storage::flags;
use ctx_storage::sys::{
    enter, is_dir, mkdir_p, os_bytes, path_of, placed, q, remove_scratch, searchable,
};

use crate::children::{bounded, End};
use crate::discovery::space;
use crate::listing::{alias_of, builtin_at, module_dir, modules, verb_exists, Drawer};
use crate::stream::Output;

const HELP: &[u8] = b"usage: ctx search \"<query>\" [--type=<type>] [--mode=<mode>] [--limit=N] [--json] [--module=<name>]
       ctx search --modes [--json]
       ctx search config <subcommand> [args...]
runs every module that carries a verb named search, in discovery order, with the shared flags only (a module's own scope flags are never forwarded), and prints one group per module: its rows (type, address, snippet, read, label), failed with its reason, or not searched; no ranking crosses modules, and zero hits is an answer; a query cannot begin with a dash, which reads as a flag and refuses (no end of options marker, a stated limit)
--limit= is a positive whole number per module (default 20); --mode= takes exact, the one registered mode and the default (ctx search --modes lists it); --type= passes to every module; --module=<name> searches one module; only the --flag=value form is taken
each module runs bounded by search.timeout in the workspace configuration (a positive whole number of seconds, default 10); a module past it is stopped with its whole process group, and reads failed
ctx search config manages search settings (load, get, set, unset, schema) in the workspace configuration; to search for the literal word 'config', put a flag first (for example, ctx search --mode=exact config)
exit codes: 0 every searched module answered (zero hits included, or no module carries a search verb); 1 a bad argument; 2 a module failed, the other groups still printed
";

fn line(b: &[u8], sink: &mut Output) {
    sink.err(&q(&[b, b"\n"]));
}

fn refuse(m: &[u8], sink: &mut Output) -> i32 {
    line(&q(&[b"ctx search: ", m]), sink);
    1
}

/// Bytes on stdout: a broken pipe ends the run by SIGPIPE unless the caller ignored or blocked
/// it.
fn out(b: &[u8], sink: &mut Output) {
    sink.out(b);
}

/// The first line of a text, its newline left out.
fn first_line(b: &[u8]) -> &[u8] {
    b.split(|&c| c == b'\n').next().unwrap_or_default()
}

/// A JSON string of a value: the quote and the backslash escaped, every control character a
/// \u escape.
fn jq_query(v: &[u8]) -> Vec<u8> {
    let mut o = vec![b'"'];
    for &c in v {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            c if c < 32 || c == 127 => o.extend_from_slice(format!("\\u{:04x}", c).as_bytes()),
            c => o.push(c),
        }
    }
    o.push(b'"');
    o
}

/// The group program's jq: a flattened value (backslashes already escaped) with its quotes
/// escaped and its control characters as \u escapes.
fn jq_flat(v: &[u8]) -> Vec<u8> {
    let mut o = vec![b'"'];
    for &c in v {
        match c {
            b'"' => o.extend_from_slice(b"\\\""),
            c if (1..32).contains(&c) || c == 127 => {
                o.extend_from_slice(format!("\\u{:04x}", c).as_bytes())
            }
            c => o.push(c),
        }
    }
    o.push(b'"');
    o
}

/// The group program's txt: a flattened value with \\ read as one backslash and \n, \t, \r as a
/// blank.
fn txt(v: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(v.len());
    let mut i = 0;
    while i < v.len() {
        if v[i] == b'\\' {
            match v.get(i + 1) {
                Some(b'\\') => {
                    o.push(b'\\');
                    i += 2;
                    continue;
                }
                Some(b'n' | b't' | b'r') => {
                    o.push(b' ');
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        o.push(v[i]);
        i += 1;
    }
    o
}

/// A failed group's error: the quote and the backslash escaped, every control character a blank.
fn jq_error(v: &[u8]) -> Vec<u8> {
    let mut o = Vec::new();
    for &c in v.iter().filter(|&&c| c != b'\n') {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            c if c < 32 || c == 127 => o.push(b' '),
            c => o.push(c),
        }
    }
    o
}

const SHARED: [&[u8]; 7] = [
    b"module",
    b"container",
    b"type",
    b"id",
    b"address",
    b"snippet",
    b"read",
];
const KEYS: [&[u8]; 8] = [
    b"module",
    b"container",
    b"type",
    b"id",
    b"address",
    b"snippet",
    b"read",
    b"label",
];

/// One module's flattened answer read as the group program reads it.
struct Answer {
    rows: Option<usize>,
    total: Option<i64>,
    mode: Vec<u8>,
    values: std::collections::BTreeMap<(usize, Vec<u8>), Vec<u8>>,
}

fn digits(b: &[u8]) -> bool {
    !b.is_empty() && b.iter().all(u8::is_ascii_digit)
}

/// awk's number of a digit run: its value, saturating.
fn num(b: &[u8]) -> i64 {
    b.iter().fold(0i64, |v, &c| {
        v.saturating_mul(10).saturating_add((c - b'0') as i64)
    })
}

impl Answer {
    fn read(flat: &[u8]) -> Answer {
        let mut a = Answer {
            rows: None,
            total: None,
            mode: Vec::new(),
            values: Default::default(),
        };
        for l in flat.split(|&c| c == b'\n') {
            if let Some(n) = l.strip_prefix(b"rows#").filter(|n| digits(n)) {
                a.rows = Some(num(n) as usize);
                continue;
            }
            if let Some(n) = l.strip_prefix(b"total:").filter(|n| digits(n)) {
                a.total = Some(num(n));
                continue;
            }
            if let Some(m) = l.strip_prefix(b"mode=") {
                a.mode = m.to_vec();
                continue;
            }
            let Some(eq) = l.iter().position(|&c| c == b'=') else {
                continue;
            };
            let path = &l[..eq];
            let parts: Vec<&[u8]> = path.split(|&c| c == b'.').collect();
            if parts.len() != 3
                || parts[0] != b"rows"
                || !digits(parts[1])
                || parts[2].is_empty()
                || !parts[2]
                    .iter()
                    .all(|c| c.is_ascii_lowercase() || *c == b'_')
            {
                continue;
            }
            a.values.insert(
                (num(parts[1]) as usize, parts[2].to_vec()),
                l[eq + 1..].to_vec(),
            );
        }
        a
    }

    fn get(&self, i: usize, k: &[u8]) -> Option<&Vec<u8>> {
        self.values.get(&(i, k.to_vec()))
    }

    /// The first defect of the answer for the module, none when it holds.
    fn check(&self, m: &[u8]) -> Option<Vec<u8>> {
        if self.total.is_none() {
            return Some(b"the answer carries no total".to_vec());
        }
        let Some(n) = self.rows else {
            return Some(b"the answer carries no rows".to_vec());
        };
        for i in 1..=n {
            for k in SHARED {
                if self.get(i, k).is_none() {
                    return Some(q(&[b"row ", i.to_string().as_bytes(), b" carries no ", k]));
                }
            }
            let got = self
                .get(i, b"module")
                .map(Vec::as_slice)
                .unwrap_or_default();
            if got != m {
                return Some(q(&[
                    b"row ",
                    i.to_string().as_bytes(),
                    b" names module ",
                    got,
                ]));
            }
        }
        None
    }

    fn json(&self, m: &[u8], alias: &[u8], asked: &[u8]) -> Vec<u8> {
        let mode = if self.mode.is_empty() {
            asked
        } else {
            &self.mode
        };
        let mut o = q(&[b"{\"module\":", &jq_flat(m), b","]);
        if !alias.is_empty() {
            o.extend_from_slice(&q(&[b"\"alias\":", &jq_flat(alias), b","]));
        }
        o.extend_from_slice(&q(&[
            b"\"status\":\"ok\",\"mode\":",
            &jq_flat(mode),
            b",\"total\":",
            self.total.unwrap_or(0).to_string().as_bytes(),
            b",\"rows\":[",
        ]));
        for i in 1..=self.rows.unwrap_or(0) {
            if i > 1 {
                o.push(b',');
            }
            o.push(b'{');
            let mut first = true;
            for k in KEYS {
                if let Some(v) = self.get(i, k) {
                    if !first {
                        o.push(b',');
                    }
                    o.extend_from_slice(&q(&[b"\"", k, b"\":", &jq_flat(v)]));
                    first = false;
                }
            }
            o.push(b'}');
        }
        o.extend_from_slice(b"]}");
        o
    }

    fn text(&self, m: &[u8], alias: &[u8]) -> Vec<u8> {
        let n = self.rows.unwrap_or(0);
        let mut o = q(&[m]);
        if !alias.is_empty() {
            o.extend_from_slice(&q(&[b" (alias of ", alias, b")"]));
        }
        o.extend_from_slice(format!(": {} of {}\n", n, self.total.unwrap_or(0)).as_bytes());
        let v = |i: usize, k: &[u8]| txt(self.get(i, k).map(Vec::as_slice).unwrap_or_default());
        for i in 1..=n {
            let label = self
                .get(i, b"label")
                .map(|l| q(&[b" [", &txt(l), b"]"]))
                .unwrap_or_default();
            o.extend_from_slice(&q(&[
                b"  ",
                &v(i, b"type"),
                b" ",
                &v(i, b"address"),
                &label,
                b": ",
                &v(i, b"snippet"),
                b"\n",
            ]));
            o.extend_from_slice(&q(&[b"    read: ", &v(i, b"read"), b"\n"]));
        }
        o
    }
}

/// The mode registry through the storage core's resolver, one name TAB description line per
/// mode; rc 2 when it cannot answer, its line on stderr.
fn modes_list(d: &Drawer, sink: &mut Output) -> Result<Vec<u8>, i32> {
    let r = placed(&q(&[&d.dir, b"/storage/scripts/driver-resolver"]));
    if !searchable(&r) {
        line(
            b"ctx search: the storage core resolver is missing, so the mode registry cannot answer",
            sink,
        );
        return Err(2);
    }
    let mut c = Command::new(path_of(&r));
    c.arg("modes")
        .current_dir(path_of(&d.root))
        .env("PWD", path_of(&d.root))
        .env("CTX_ROOT", path_of(&d.root))
        .stdin(Stdio::null())
        .stderr(Stdio::inherit());
    ctx_storage::entry::child(&mut c);
    match c.output() {
        Ok(o) if o.status.success() => Ok(crate::run::cmdsub(&o.stdout)),
        _ => Err(2),
    }
}

/// The registry's names, each line's first tab field.
fn mode_names(reg: &[u8]) -> Vec<&[u8]> {
    reg.split(|&c| c == b'\n')
        .map(|l| l.split(|&c| c == b'\t').next().unwrap_or_default())
        .filter(|n| !n.is_empty())
        .collect()
}

fn modes_answer(reg: &[u8], json: bool) -> Vec<u8> {
    let rows = reg.split(|&c| c == b'\n').map(|l| {
        let mut f = l.splitn(2, |&c| c == b'\t');
        (
            f.next().unwrap_or_default(),
            f.next()
                .unwrap_or_default()
                .split(|&c| c == b'\t')
                .next()
                .unwrap_or_default(),
        )
    });
    let esc = |v: &[u8]| -> Vec<u8> {
        v.iter()
            .flat_map(|&c| {
                if c == b'\\' || c == b'"' {
                    vec![b'\\', c]
                } else {
                    vec![c]
                }
            })
            .collect()
    };
    if json {
        let parts: Vec<Vec<u8>> = rows
            .filter(|(n, _)| !n.is_empty())
            .map(|(n, d)| {
                q(&[
                    b"{\"name\":\"",
                    &esc(n),
                    b"\",\"description\":\"",
                    &esc(d),
                    b"\"}",
                ])
            })
            .collect();
        return q(&[b"[", &parts.join(&b','), b"]\n"]);
    }
    rows.filter(|(n, _)| !n.is_empty())
        .map(|(n, d)| {
            q(&[
                n,
                &vec![b' '; 10usize.saturating_sub(n.len())],
                b" ",
                d,
                b"\n",
            ])
        })
        .collect::<Vec<_>>()
        .concat()
}

/// search.timeout through the configuration owner's reader: 10 when absent or empty; a value
/// that is not a positive whole number refuses rc 1, a configuration the reader refuses rc 2.
fn timeout(d: &Drawer, sink: &mut Output) -> Result<Duration, i32> {
    let v = match ctx_storage::conf::get_file(&q(&[&d.dir, b"/config"]), b"search.timeout") {
        Ok(Some(v)) if !v.is_empty() => v,
        Ok(_) => b"10".to_vec(),
        Err(l) => {
            line(&l, sink);
            return Err(2);
        }
    };
    if !digits(&v) || v[0] == b'0' {
        return Err(refuse(
            &q(&[
                b"search.timeout takes a positive whole number of seconds: '",
                &v,
                b"'",
            ]),
            sink,
        ));
    }
    Ok(Duration::from_secs(
        u64::try_from(num(&v)).unwrap_or(u64::MAX),
    ))
}

pub fn main(d: &Drawer, args: &[OsString], sink: &mut Output) -> i32 {
    let a: Vec<Vec<u8>> = args.iter().map(|s| os_bytes(s)).collect();
    if let [h] = a.as_slice() {
        if matches!(
            flags::classify(h),
            flags::Kind::Flag {
                name: b"help",
                value: None
            } | flags::Kind::Short(b"-h")
        ) {
            out(HELP, sink);
            return 0;
        }
    }
    if a.first().is_some_and(|f| f == b"config") {
        let inputs = crate::inputs::gather(&d.root, &d.dir);
        return crate::config::assembly::owner_at(
            &inputs,
            b"search",
            b"ctx search config",
            b"",
            &a[1..],
            sink,
        );
    }
    let (mut query, mut qset, mut ty, mut mode, mut limit) = (
        Vec::new(),
        false,
        Vec::new(),
        b"exact".to_vec(),
        b"20".to_vec(),
    );
    let (mut json, mut module, mut modset, mut modes, mut flags) =
        (false, Vec::new(), false, false, false);
    const FLAGS: &[flags::Flag] = &[
        flags::value(b"type"),
        flags::value(b"mode"),
        flags::value(b"limit"),
        flags::value(b"module"),
        flags::word(b"json"),
        flags::word(b"modes"),
    ];
    let mut rd = flags::Reader::new(FLAGS, &a);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"type",
                value: Some(v),
                ..
            }) => {
                ty = v.to_vec();
                flags = true;
            }
            Ok(flags::Item::Flag {
                name: b"mode",
                value: Some(v),
                ..
            }) => {
                mode = v.to_vec();
                flags = true;
            }
            Ok(flags::Item::Flag {
                name: b"limit",
                value: Some(v),
                ..
            }) => {
                limit = v.to_vec();
                flags = true;
            }
            Ok(flags::Item::Flag {
                name: b"module",
                value: Some(v),
                ..
            }) => {
                module = v.to_vec();
                modset = true;
                flags = true;
            }
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => json = true,
            Ok(flags::Item::Flag {
                name: b"modes",
                value: None,
                ..
            }) => modes = true,
            Ok(flags::Item::Short(s)) => {
                return refuse(&q(&[
                    b"unknown option '",
                    s,
                    b"' (the --flag=value forms: --type=, --mode=, --limit=, --module=, and --json; or --modes)",
                ]), sink);
            }
            Ok(flags::Item::Word(w)) => {
                if qset {
                    return refuse(&q(&[b"unexpected argument '", w, b"' (one query)"]), sink);
                }
                query = w.to_vec();
                qset = true;
            }
            Ok(flags::Item::Flag { raw, .. }) => {
                return refuse(&q(&[
                    b"unknown option '",
                    raw,
                    b"' (the --flag=value forms: --type=, --mode=, --limit=, --module=, and --json; or --modes)",
                ]), sink);
            }
            Err(raw) => {
                return refuse(&q(&[
                    b"unknown option '",
                    raw,
                    b"' (the --flag=value forms: --type=, --mode=, --limit=, --module=, and --json; or --modes)",
                ]), sink);
            }
        }
    }
    if modes {
        if qset || flags {
            return refuse(b"--modes takes no query and no flag but --json", sink);
        }
        return match modes_list(d, sink) {
            Ok(reg) => {
                out(&modes_answer(&reg, json), sink);
                0
            }
            Err(rc) => rc,
        };
    }
    if !qset {
        return refuse(
            b"a query is required: ctx search \"<query>\" (or ctx search --modes)",
            sink,
        );
    }
    if query.contains(&b'\r') {
        return refuse(b"a carriage return in the query", sink);
    }
    if query.contains(&b'\n') {
        return refuse(b"a newline in the query (one line)", sink);
    }
    if query.iter().all(|&c| space(c)) {
        return refuse(b"empty query", sink);
    }
    if !digits(&limit) || limit[0] == b'0' {
        return refuse(
            &q(&[b"--limit takes a positive whole number: '", &limit, b"'"]),
            sink,
        );
    }
    if !mode.first().is_some_and(u8::is_ascii_lowercase)
        || !mode
            .iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_' || *c == b'-')
    {
        return refuse(&q(&[b"malformed mode '", &mode, b"'"]), sink);
    }
    if !ty
        .iter()
        .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(c))
    {
        return refuse(&q(&[b"malformed type '", &ty, b"'"]), sink);
    }
    if mode != b"exact" {
        let reg = match modes_list(d, sink) {
            Ok(r) => r,
            Err(rc) => return rc,
        };
        let names = mode_names(&reg);
        if !names.contains(&mode.as_slice()) {
            return refuse(
                &q(&[
                    b"mode '",
                    &mode,
                    b"' is not registered; registered modes: ",
                    &names.join(&b", "[..]),
                ]),
                sink,
            );
        }
    }
    let bound = match timeout(d, sink) {
        Ok(b) => b,
        Err(rc) => return rc,
    };
    let r = d.reserved();
    let mut mods = modules(d, &r).0;
    if modset {
        if module.is_empty() {
            return refuse(b"--module= names no module", sink);
        }
        if !mods.contains(&module) {
            let by: Vec<Vec<u8>> = mods
                .iter()
                .filter(|c| alias_of(d, c).is_some_and(|(o, _)| o == module))
                .cloned()
                .collect();
            match by.as_slice() {
                [] => return refuse(&q(&[b"unknown module ", &module]), sink),
                [one] => module = one.clone(),
                _ => {
                    return refuse(
                        &q(&[
                            b"module ",
                            &module,
                            b" is installed under several aliases (",
                            &by.join(&b' '),
                            b"); name one",
                        ]),
                        sink,
                    )
                }
            }
        }
        if !module_dir(d, &module).is_some_and(|md| verb_exists(d, &md, b"search")) {
            return refuse(&q(&[b"module ", &module, b" carries no search verb"]), sink);
        }
        mods = vec![module];
    }
    if enter(&d.root).is_none() {
        line(
            &q(&[b"ctx search: cannot enter workspace root: ", &d.root]),
            sink,
        );
        return 2;
    }
    let tmp = d.tmp();
    let own = crate::children::scratch_root(&tmp, sink);
    let pid = std::process::id().to_string();
    if let Some(o) = &own {
        crate::children::hold(o);
    }
    crate::children::arm();
    let mut child_args: Vec<Vec<u8>> = vec![query.clone()];
    if !ty.is_empty() {
        child_args.push(q(&[b"--type=", &ty]));
    }
    child_args.push(q(&[b"--mode=", &mode]));
    child_args.push(q(&[b"--limit=", &limit]));
    child_args.push(b"--json".to_vec());
    let (mut groups, mut text, mut errs) = (Vec::<Vec<u8>>::new(), Vec::new(), Vec::new());
    let (mut searched, mut failed, mut none) = (0, Vec::<Vec<u8>>::new(), Vec::<Vec<u8>>::new());
    for m in &mods {
        let Some(md) = module_dir(d, m) else {
            continue;
        };
        let alias = alias_of(d, m).map(|(o, _)| o).unwrap_or_default();
        let akey = if alias.is_empty() {
            Vec::new()
        } else {
            q(&[b"\"alias\":\"", &alias, b"\","])
        };
        if !verb_exists(d, &md, b"search") {
            none.push(m.clone());
            groups.push(q(&[
                b"{\"module\":\"",
                m,
                b"\",",
                &akey,
                b"\"status\":\"not searched\"}",
            ]));
            continue;
        }
        searched += 1;
        let io = q(&[
            &tmp,
            b"/verb.",
            pid.as_bytes(),
            b".search-",
            searched.to_string().as_bytes(),
            b".io",
        ]);
        let scratch = q(&[
            &tmp,
            b"/verb.",
            pid.as_bytes(),
            b".search-",
            searched.to_string().as_bytes(),
        ]);
        crate::children::hold(&io);
        crate::children::hold(&scratch);
        let (rc, outb, errb) = child(d, m, &md, &child_args, &io, &scratch, bound);
        let reason = match rc {
            None => q(&[
                b"no answer within the bound of ",
                bound.as_secs().to_string().as_bytes(),
                b" s (search.timeout)",
            ]),
            Some(0) => match ctx_storage::json::flatten(&outb) {
                Err(what) => q(&[
                    b"malformed answer: json.awk: error: malformed storage answer: ",
                    &what,
                ]),
                Ok(flat) => {
                    let ans = Answer::read(&flat);
                    match ans.check(m) {
                        Some(why) => why,
                        None => {
                            groups.push(ans.json(m, &alias, &mode));
                            text.extend_from_slice(&q(&[
                                &crate::run::cmdsub(&ans.text(m, &alias)),
                                b"\n",
                            ]));
                            if !errb.is_empty() {
                                let lines: Vec<Vec<u8>> = errb
                                    .strip_suffix(b"\n")
                                    .unwrap_or(&errb)
                                    .split(|&c| c == b'\n')
                                    .map(|l| q(&[m, b": ", l]))
                                    .collect();
                                errs.extend_from_slice(&q(&[
                                    &crate::run::cmdsub(&lines.join(&b'\n')),
                                    b"\n",
                                ]));
                            }
                            Vec::new()
                        }
                    }
                }
            },
            Some(rc) => {
                let first = first_line(&errb);
                if first.is_empty() {
                    q(&[b"the search exited ", rc.to_string().as_bytes()])
                } else {
                    first.to_vec()
                }
            }
        };
        if !reason.is_empty() {
            failed.push(m.clone());
            groups.push(q(&[
                b"{\"module\":\"",
                m,
                b"\",",
                &akey,
                b"\"status\":\"failed\",\"error\":\"",
                &jq_error(&reason),
                b"\"}",
            ]));
            let al = if alias.is_empty() {
                Vec::new()
            } else {
                q(&[b" (alias of ", &alias, b")"])
            };
            text.extend_from_slice(&q(&[m, &al, b": failed: ", &reason, b"\n"]));
        }
        remove_scratch(&io);
        remove_scratch(&scratch);
        crate::children::release(&io);
        crate::children::release(&scratch);
    }
    if let Some(o) = &own {
        remove_scratch(o);
    }
    if json {
        out(
            &q(&[
                b"{\"query\":",
                &jq_query(&query),
                b",\"groups\":[",
                &groups.join(&b','),
                b"]}\n",
            ]),
            sink,
        );
    } else {
        let names = |v: &[Vec<u8>]| {
            if v.is_empty() {
                Vec::new()
            } else {
                q(&[b" (", &v.join(&b", "[..]), b")"])
            }
        };
        let mut t = text;
        t.extend_from_slice(format!("searched {searched}, failed {}", failed.len()).as_bytes());
        t.extend_from_slice(&names(&failed));
        t.extend_from_slice(format!(", not searched {}", none.len()).as_bytes());
        t.extend_from_slice(&names(&none));
        if searched == 0 {
            t.extend_from_slice(b": no module carries a search verb");
        }
        t.push(b'\n');
        out(&t, sink);
    }
    if !errs.is_empty() {
        sink.err(&errs);
    }
    if failed.is_empty() {
        0
    } else {
        2
    }
}

/// The module's declared search command, its manifest's command line named search; none when
/// the manifest declares none or cannot be read.
fn declared_search(md: &[u8]) -> Option<crate::discovery::Command> {
    crate::discovery::manifest(&q(&[md, b"/module"]))
        .ok()?
        .commands
        .into_iter()
        .find(|c| c.name == b"search")
}

/// One module's search as a bounded child: the dispatch exports, its own scratch root, the
/// fan out marker, no stdin, stdout and stderr into files of its io folder; its exit code (none
/// past the bound) and both streams. A builtin module runs its own search verb through the
/// binary; any other module runs its declared search command, a program, its fixed arguments
/// and then the caller's; a module without a declared search keeps the shell's launch of
/// scripts/search.
fn child(
    d: &Drawer,
    m: &[u8],
    md: &[u8],
    args: &[Vec<u8>],
    io: &[u8],
    scratch: &[u8],
    bound: Duration,
) -> (Option<i32>, Vec<u8>, Vec<u8>) {
    let fail = (None, Vec::new(), Vec::new());
    remove_scratch(io);
    remove_scratch(scratch);
    if !mkdir_p(io) || !mkdir_p(scratch) || !is_dir(io) {
        return fail;
    }
    let (o, e) = (q(&[io, b"/out"]), q(&[io, b"/err"]));
    let (Ok(of), Ok(ef)) = (
        std::fs::File::create(path_of(&o)),
        std::fs::File::create(path_of(&e)),
    ) else {
        return fail;
    };
    let native_verb = builtin_at(d, md).and_then(|b| b.verb(b"search")).is_some();
    // The program the spawn-error line names: the ctx binary, the declared program, or the
    // shell's fallback path.
    let what: Vec<u8>;
    let mut c = if native_verb {
        what = d.ctx_bin();
        let mut c = Command::new(path_of(&d.ctx_bin()));
        c.arg(path_of(m)).arg("search");
        c
    } else if let Some(cmd) = declared_search(md) {
        what = if cmd.program.contains(&b'/') {
            q(&[md, b"/", &cmd.program])
        } else {
            cmd.program.clone()
        };
        match crate::program::command(md, &cmd.program, &cmd.args) {
            Ok(c) => c,
            Err(line) => return (Some(127), Vec::new(), q(&[&line, b"\n"])),
        }
    } else {
        what = q(&[md, b"/scripts/search"]);
        let file = q(&[md, b"/scripts/search"]);
        #[cfg(unix)]
        {
            if searchable(&file) {
                Command::new(path_of(&file))
            } else {
                let mut c = Command::new("sh");
                c.arg(path_of(&file));
                c
            }
        }
        #[cfg(windows)]
        {
            match ctx_storage::sys::program(&file) {
                Ok(c) => c,
                Err(name) => {
                    let line = q(&[
                        b"ctx: ",
                        &ctx_storage::sys::missing_interpreter(&file, &name),
                        b"\n",
                    ]);
                    let _ = std::fs::write(path_of(&e), &line);
                    return (Some(127), Vec::new(), line);
                }
            }
        }
        #[cfg(not(any(unix, windows)))]
        {
            Command::new(path_of(&file))
        }
    };
    c.args(args.iter().map(|a| path_of(a)))
        .current_dir(path_of(&d.root))
        .env("PWD", path_of(&d.root))
        .env("CTX_ROOT", path_of(&d.root))
        .env("CTX_MODULE_DIR", path_of(md))
        .env("CTX_MODULE", path_of(m))
        .env("CTX_BIN", path_of(&d.ctx_bin()))
        .env("CTX_SCRATCH_ROOT", path_of(scratch))
        .env("CTX_SEARCH_FANOUT", "1")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::from(of))
        .stderr(Stdio::from(ef));
    let rc = match bounded(&mut c, io, Some(bound)) {
        Ok(End::Rc(rc)) => Some(rc),
        Ok(End::Over) => None,
        Err(x) => {
            let _ = std::fs::write(
                path_of(&e),
                q(&[
                    &what,
                    b": ",
                    x.to_string()
                        .split(" (os error")
                        .next()
                        .unwrap_or_default()
                        .as_bytes(),
                    b"\n",
                ]),
            );
            Some(if x.kind() == std::io::ErrorKind::NotFound {
                127
            } else {
                126
            })
        }
    };
    let read = |p: &[u8]| std::fs::read(path_of(p)).unwrap_or_default();
    (rc, read(&o), read(&e))
}
