//! store-move: the storage core's private move engine, answering the shell tool's calling
//! convention byte for byte. It moves the records of every namespace the core's declaration
//! listing names from one storage driver to another through the core resolver, the driver
//! named by `--driver=<name>` on every call and the namespace as the store function's argument,
//! so every dispatch gate applies; the freeze token passes through the environment.
//!
//!   store-move preflight `<source>` `<target>`     every check, nothing written
//!   store-move copy `<source>` `<target>`          the preflight, then the copy and its verify
//!   store-move check <source>                  after the switch: the source against the configured driver
//!   store-move unwind `<target>`                 deletes the keys this run wrote that the target still lists
//!   store-move retire `<source>` `<backup|delete>` `<stamp>` [--rescan]
//!
//! The run folder (CTX_SCRATCH_ROOT, else the drawer's scratch folder store-move) keeps the
//! run's state across commands; each command works in one folder inside it, removed on exit
//! and on a hangup, interrupt, or termination (129, 130, 143), which stop the call in flight.
//! A refusal is one stderr line, `store-move <command>: error: <message> (<CODE>)`, its keys,
//! counts, or diagnosis on indented lines after it.

use std::collections::HashMap;
use std::ffi::OsString;
use std::io::Write;
use std::process::Command;

use crate::json::{after, flatten, joined, lines, listed_keys};
use crate::keyrule::{admits, key_ok, multi, pattern_admits, segments};
use crate::sys::{
    env_bytes, find, is_dir, is_file, mkdir_p, os_bytes, path_of, placed, q, searchable, writable,
};
use crate::tool::{self, first_line, locked, relay_parse, run_files, say, slurp};

const BATCH: u64 = 200;
const BYTES: i64 = 8_388_608;
const INVALID: &[u8] = b"ERR_INVALID_ARGUMENT";
const READ: &[u8] = b"ERR_STORAGE_READ";
const WRITE: &[u8] = b"ERR_STORAGE_WRITE";
const NOT_FOUND: &[u8] = b"ERR_DRIVER_NOT_FOUND";
const SCRATCH: &[u8] = b"the move's scratch folder cannot be written";

/// The source's list count and storage health of one namespace, as the preflight read them.
type Seen = HashMap<Vec<u8>, (Vec<u8>, Vec<u8>)>;

struct Sm {
    label: Vec<u8>,
    cmd: Vec<u8>,
    src: Vec<u8>,
    dst: Vec<u8>,
    answer: Vec<u8>,
    stamp: Vec<u8>,
    rescan: bool,
    resolver: Vec<u8>,
    data: Vec<u8>,
    clear: Vec<u8>,
    ws: Vec<u8>,
    run: Vec<u8>,
    work: Vec<u8>,
    none: Vec<u8>,
    ns: Vec<Vec<u8>>,
    kept: Vec<u8>,
}

/// A shell test's integer: digits with an optional sign, nothing else.
fn int(s: &[u8]) -> Option<i64> {
    let d = s
        .strip_prefix(b"-")
        .or_else(|| s.strip_prefix(b"+"))
        .unwrap_or(s);
    if d.is_empty() || !d.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(s).ok()?.parse().ok()
}

/// A shell arithmetic operand of a count a tool printed: its decimal value, else 0.
fn num(s: &[u8]) -> u64 {
    std::str::from_utf8(s)
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(0)
}

/// The records of `tr '{' '\n' < <dump>`.
fn braces(d: &[u8]) -> Vec<u8> {
    d.iter()
        .map(|&c| if c == b'{' { b'\n' } else { c })
        .collect()
}

const KEY_OPEN: &[u8] = b"\"key\":\"";
const VALUE_AT: &[u8] = b"\",\"value_b64\":\"";

/// sm_items: the item count of a store.scan answer.
fn sm_items(dump: &[u8]) -> usize {
    lines(&braces(dump))
        .filter(|r| r.starts_with(KEY_OPEN))
        .count()
}

/// sm_dump_keys: the keys of a store.scan answer, one per line.
fn sm_dump_keys(dump: &[u8]) -> Vec<u8> {
    let mut o = Vec::new();
    for r in lines(&braces(dump)) {
        if let Some(s) = r.strip_prefix(KEY_OPEN) {
            if let Some(i) = find(s, VALUE_AT) {
                o.extend_from_slice(&s[..i]);
                o.push(b'\n');
            }
        }
    }
    o
}

/// SM_BUILD_AWK: the scan line turned into batch payloads of at most 200 puts and 8 MiB of
/// decoded values (a larger value alone), the scan's key and base64 strings copied as they
/// are; the item count and the payloads, or none for a scan out of its shape.
fn sm_build(dump: &[u8], ns: &[u8]) -> Option<(usize, Vec<Vec<u8>>)> {
    let hdr = q(&[b"\"namespace\":\"", ns, b"\",\"items\":["]);
    let t = braces(dump);
    let (mut bad, mut done) = (false, false);
    let mut batches: Vec<Vec<u8>> = Vec::new();
    let (mut c, mut bytes, mut n) = (0u64, 0i64, 0usize);
    for (nr, r) in lines(&t).enumerate() {
        if nr == 0 {
            bad |= !r.is_empty();
            continue;
        }
        if nr == 1 {
            if r == q(&[&hdr, b"]}"]) {
                done = true;
            } else if r != hdr {
                bad = true;
            }
            continue;
        }
        if bad || done {
            bad = true;
            continue;
        }
        let Some(s) = r.strip_prefix(KEY_OPEN) else {
            bad = true;
            continue;
        };
        let Some(i) = find(s, VALUE_AT) else {
            bad = true;
            continue;
        };
        let k = &s[..i];
        let mut v = &s[i + VALUE_AT.len()..];
        if let Some(x) = v.strip_suffix(b"\"},") {
            v = x;
        } else if let Some(x) = v.strip_suffix(b"\"}]}") {
            v = x;
            done = true;
        } else {
            bad = true;
            continue;
        }
        let l = v.len();
        let mut d = (l / 4 * 3) as i64;
        if l > 0 && v[l - 1] == b'=' {
            d -= 1;
        }
        if l > 1 && v[l - 2] == b'=' {
            d -= 1;
        }
        if c > 0 && (c >= BATCH || bytes + d > BYTES) {
            c = 0;
            bytes = 0;
        }
        if c == 0 {
            batches.push(Vec::new());
        }
        if let Some(b) = batches.last_mut() {
            b.extend_from_slice(&q(&[b"action=put\nkey=", k, b"\nvalue_b64=", v, b"\n"]));
        }
        c += 1;
        bytes += d;
        n += 1;
    }
    (!bad && done).then_some((n, batches))
}

/// SM_DIAG_AWK: the per key diagnosis of two differing dumps, sorted.
fn sm_diag(sd: &[u8], td: &[u8]) -> Vec<u8> {
    fn kv(r: &[u8]) -> Option<(&[u8], &[u8])> {
        let s = r.strip_prefix(KEY_OPEN)?;
        let i = find(s, VALUE_AT)?;
        let v = &s[i + VALUE_AT.len()..];
        let v = v
            .strip_suffix(b"\"}]}")
            .or_else(|| v.strip_suffix(b"\"},"))
            .unwrap_or(v);
        Some((&s[..i], v))
    }
    let (ts, tt) = (braces(sd), braces(td));
    let src: HashMap<&[u8], &[u8]> = lines(&ts).filter_map(kv).collect();
    let dst: HashMap<&[u8], &[u8]> = lines(&tt).filter_map(kv).collect();
    let mut out: Vec<Vec<u8>> = Vec::new();
    for (k, v) in &src {
        match dst.get(k) {
            None => out.push(q(&[b"  ", k, b": missing in the target"])),
            Some(w) if w != v => out.push(q(&[b"  ", k, b": the value differs"])),
            _ => {}
        }
    }
    for k in dst.keys() {
        if !src.contains_key(k) {
            out.push(q(&[b"  ", k, b": extra in the target"]));
        }
    }
    out.sort();
    out.into_iter().flat_map(|l| q(&[&l, b"\n"])).collect()
}

/// A number as awk reads the front of a string (blanks, a sign, digits, a fraction, an
/// exponent), 0 when none.
fn awk_num(s: &[u8]) -> f64 {
    let t = s
        .iter()
        .skip_while(|c| matches!(c, b' ' | b'\t' | b'\n'))
        .copied()
        .collect::<Vec<u8>>();
    let mut end = 0;
    let mut best = 0;
    if matches!(t.first(), Some(b'+' | b'-')) {
        end = 1;
    }
    let digits = |from: usize| t[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    let n = digits(end);
    end += n;
    let mut any = n > 0;
    if any {
        best = end;
    }
    if t.get(end) == Some(&b'.') {
        let f = digits(end + 1);
        if f > 0 || any {
            end += 1 + f;
            any = true;
            best = end;
        }
    }
    if any && matches!(t.get(end), Some(b'e' | b'E')) {
        let mut e = end + 1;
        if matches!(t.get(e), Some(b'+' | b'-')) {
            e += 1;
        }
        let x = digits(e);
        if x > 0 {
            best = e + x;
        }
    }
    std::str::from_utf8(&t[..best])
        .ok()
        .and_then(|x| x.parse().ok())
        .unwrap_or(0.0)
}

/// SM_LO_AWK: a posix source's leftovers answer read into the line refusing its refused keys
/// and keys outside the document rules, and the note naming every other kind it counts.
fn sm_leftovers(flat: &[u8], ns: &[u8]) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    let mut order: Vec<Vec<u8>> = Vec::new();
    let mut count: HashMap<Vec<u8>, f64> = HashMap::new();
    let mut bytes: HashMap<Vec<u8>, f64> = HashMap::new();
    for l in lines(flat) {
        let (path, v) = match l.iter().position(|&c| c == b':') {
            Some(p) => (&l[..p], &l[p + 1..]),
            None => (&l[..0], l),
        };
        let a = segments_dot(path);
        if a.len() == 4 && a[1] == b"kinds" && (a[0] == b"root" || a[0] == b"fallback") {
            if !order.iter().any(|o| o == a[2]) {
                order.push(a[2].to_vec());
            }
            if a[3] == b"count" {
                *count.entry(a[2].to_vec()).or_insert(0.0) += awk_num(v);
            } else if a[3] == b"bytes" {
                *bytes.entry(a[2].to_vec()).or_insert(0.0) += awk_num(v);
            }
        }
    }
    let c = |k: &[u8]| count.get(k).copied().unwrap_or(0.0);
    let d = |x: f64| (x.trunc() as i64).to_string().into_bytes();
    let refused = c(b"refused_keys");
    let outside = c(b"outside_keys");
    let left = (refused + outside > 0.0).then(|| {
        let how: &[u8] = match ns {
            b"unit" => b"preview the sweep with ctx unit migrate --sweep --dry-run --all",
            b"store" => b"preview the sweep with ctx store check --leftovers --sweep --dry-run",
            _ => b"no sweep serves this namespace, so clearing them is the human's own act",
        };
        q(&[
            b"  ",
            ns,
            b": refused keys ",
            &d(refused),
            b", keys outside the document rules ",
            &d(outside),
            b"; ",
            how,
            b"\n",
        ])
    });
    let mut s: Vec<u8> = Vec::new();
    for t in &order {
        if t == b"refused_keys" || t == b"outside_keys" || c(t) == 0.0 {
            continue;
        }
        if !s.is_empty() {
            s.extend_from_slice(b", ");
        }
        s.extend_from_slice(&q(&[
            t,
            b" ",
            &d(c(t)),
            b" (",
            &d(bytes.get(t).copied().unwrap_or(0.0)),
            b" bytes)",
        ]));
    }
    let note = (!s.is_empty()).then(|| {
        q(&[
            ns,
            b": the source's posix store also holds ",
            &s,
            b" beside its records; the move leaves them in place",
        ])
    });
    (left, note)
}

/// awk's split(path, a, /\./): no piece for an empty path.
fn segments_dot(p: &[u8]) -> Vec<&[u8]> {
    if p.is_empty() {
        return Vec::new();
    }
    p.split(|&c| c == b'.').collect()
}

/// A document pattern of the declaration, split at its slashes.
struct DocPat {
    segs: Vec<Vec<u8>>,
}

/// isdoc: every key a document when the declaration names no document pattern, else a key
/// one of them matches.
fn isdoc(key: &[u8], pats: &[DocPat]) -> bool {
    if pats.is_empty() {
        return true;
    }
    let ks = segments(key);
    pats.iter().any(|p| admits(&p.segs, &ks))
}

/// sm_refuse with no Sm at hand: the one refusal line, then the run's work folder removed.
fn refuse_as(label: &[u8], rc: i32, code: &[u8], msg: &[u8], detail: &[u8]) -> ! {
    tool::refuse(
        label,
        crate::fail::Refusal::with_detail(rc, code, msg, detail),
    )
}

fn write_file(p: &[u8], b: &[u8]) -> bool {
    locked(|| std::fs::write(path_of(p), b).is_ok())
}

/// The move's empty stdin file in the work folder: a native Windows process cannot open
/// `/dev/null`, so every core call reads this real empty file instead. It is made once, under
/// the work folder's cleanup, and its bytes are the empty stream the calls got before.
fn empty_input(work: &[u8]) -> Option<Vec<u8>> {
    let p = q(&[work, b"/none"]);
    write_file(&p, b"").then_some(p)
}

/// rm -f <run>/<prefix>*: the files of the run folder whose names open with the prefix.
fn remove_glob(dir: &[u8], prefix: &[u8]) {
    for n in crate::sys::names(dir).unwrap_or_default() {
        if n.starts_with(prefix) {
            let _ = locked(|| std::fs::remove_file(path_of(&q(&[dir, b"/", &n]))));
        }
    }
}

impl Sm {
    fn refuse(&self, rc: i32, code: &[u8], msg: &[u8]) -> ! {
        refuse_as(&self.label, rc, code, msg, b"")
    }

    fn refuse_with(&self, rc: i32, code: &[u8], msg: &[u8], detail: &[u8]) -> ! {
        refuse_as(&self.label, rc, code, msg, detail)
    }

    fn note(&self, msg: &[u8]) {
        tool::warn(&q(&[&self.label, b": note: ", msg, b"\n"]));
    }

    fn at(&self, name: &[u8]) -> Vec<u8> {
        q(&[&self.work, b"/", name])
    }

    fn state_path(&self, name: &[u8]) -> Vec<u8> {
        q(&[&self.run, b"/", name])
    }

    /// sm_state: a run state file's first line, empty when absent.
    fn sm_state(&self, name: &[u8]) -> Vec<u8> {
        let p = self.state_path(name);
        if !is_file(&p) {
            return Vec::new();
        }
        first_line(&slurp(&p)).to_vec()
    }

    /// The move state's first field (`sm_state move | cut -f 1`).
    fn moved_from(&self) -> Vec<u8> {
        let m = self.sm_state(b"move");
        m.split(|&c| c == b'\t').next().unwrap_or_default().to_vec()
    }

    /// sm_run: one storage core call from the workspace root, CTX_DIR unset and the root and
    /// the work folder exported.
    fn sm_run(&self, input: &[u8], out: &[u8], err: &[u8], prog: &[u8], args: &[&[u8]]) -> i32 {
        let mut c = Command::new(path_of(prog));
        c.args(args.iter().map(|a| path_of(a).into_os_string()));
        c.env_remove("CTX_DIR")
            .env("CTX_ROOT", path_of(&self.ws))
            .env("CTX_STORE_WORKSPACE", path_of(&self.ws))
            .env("CTX_SCRATCH_ROOT", path_of(&self.work))
            .env("PWD", path_of(&self.ws))
            .env("LC_ALL", "C");
        c.current_dir(path_of(&self.ws));
        run_files(&mut c, input, out, err)
    }

    /// sm_call: one store function through the resolver, the driver named (or the configured
    /// one), its stderr in the work folder's err file.
    fn sm_call(&self, input: &[u8], out: &[u8], driver: &[u8], func: &[u8], ns: &[u8]) -> i32 {
        let flag = q(&[b"--driver=", driver]);
        let args: Vec<&[u8]> = if driver.is_empty() {
            vec![func, ns]
        } else {
            vec![&flag, func, ns]
        };
        self.sm_run(input, out, &self.at(b"err"), &self.resolver, &args)
    }

    /// sm_list_raw: the source's raw key listing through the move engine's raw-list command,
    /// the driver named, so the preflight names every key outside the key rule.
    fn sm_list_raw(&self, out: &[u8], driver: &[u8], ns: &[u8]) -> i32 {
        let flag = q(&[b"--driver=", driver]);
        self.sm_run(
            &self.none,
            out,
            &self.at(b"err"),
            &self.resolver,
            &[&flag, b"move-list", ns],
        )
    }

    /// sm_relay: the refusal re-framed from a storage line, its message and code kept (the
    /// given code when it carries none), its rc 1 or 2 kept, or the rc and code forced.
    fn sm_relay(&self, rc: i32, line: &[u8], code: &[u8], lead: &[u8], forced: Option<i32>) -> ! {
        let (mut msg, found) = relay_parse(line);
        if msg.is_empty() {
            msg = format!("exited {rc}").into_bytes();
        }
        let (rrc, code) = match forced {
            Some(f) => (f, code.to_vec()),
            None => (
                if rc == 1 { 1 } else { 2 },
                found.unwrap_or_else(|| code.to_vec()),
            ),
        };
        self.refuse(rrc, &code, &q(&[lead, b": ", &msg]))
    }

    fn relay_err(&self, rc: i32, code: &[u8], lead: &[u8]) -> ! {
        self.sm_relay(rc, first_line(&slurp(&self.at(b"err"))), code, lead, None)
    }

    /// sm_driver: the driver resolves and passes its handshake; a failing line naming a path
    /// is left out of the refusal.
    fn sm_driver(&self, name: &[u8]) {
        let rc = self.sm_run(
            &self.none,
            &self.at(b"cap"),
            &self.at(b"err"),
            &self.resolver,
            &[b"capability", name],
        );
        if rc == 0 {
            return;
        }
        let err = slurp(&self.at(b"err"));
        let mut line = first_line(&err).to_vec();
        if line.contains(&b'/') {
            line = q(&[
                b"the storage driver '",
                name,
                b"' cannot be resolved or fails its handshake",
            ]);
        }
        self.sm_relay(
            rc,
            &line,
            NOT_FOUND,
            &q(&[b"the storage driver '", name, b"' cannot be used"]),
            None,
        )
    }

    /// sm_configured: the configured driver resolves to the named one; the two resolved
    /// executables compared, never printed.
    fn sm_configured(&self, name: &[u8]) -> bool {
        let rc = self.sm_run(
            &self.none,
            &self.at(b"where.c"),
            &self.at(b"err"),
            &self.resolver,
            &[b"resolve"],
        );
        if rc != 0 {
            self.relay_err(
                rc,
                NOT_FOUND,
                b"the configured storage driver cannot be resolved",
            );
        }
        let rc = self.sm_run(
            &self.none,
            &self.at(b"where.n"),
            &self.at(b"err"),
            &self.resolver,
            &[b"resolve", name],
        );
        if rc != 0 {
            self.relay_err(
                rc,
                NOT_FOUND,
                &q(&[b"the storage driver '", name, b"' cannot be resolved"]),
            );
        }
        match (
            std::fs::read(path_of(&self.at(b"where.c"))),
            std::fs::read(path_of(&self.at(b"where.n"))),
        ) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        }
    }

    /// sm_flat: the answer file flattened.
    fn flat(&self, file: &[u8]) -> Option<Vec<u8>> {
        flatten(&slurp(file)).ok()
    }

    /// sm_list_n: the key count of a store.list answer.
    fn list_n(&self, file: &[u8]) -> Option<Vec<u8>> {
        let f = self.flat(file)?;
        joined(after(&f, b"keys#"))
    }

    /// sm_present: present or absent from a storage.health answer.
    fn present(&self, file: &[u8]) -> Option<Vec<u8>> {
        let f = self.flat(file)?;
        joined(after(&f, b"store="))
    }

    /// sm_namespaces: the first column of the core's declaration listing, and the kept ones
    /// with the package that kept them.
    fn sm_namespaces(&mut self) {
        for (arg, what) in [
            (
                &b"--list"[..],
                &b"the namespace listing left a module out: "[..],
            ),
            (
                b"--retained",
                b"the kept data listing left a namespace out: ",
            ),
        ] {
            let out = self.at(
                if matches!(
                    crate::flags::classify(arg),
                    crate::flags::Kind::Flag {
                        name: b"list",
                        value: None
                    }
                ) {
                    b"ns.list"
                } else {
                    b"ns.kept"
                },
            );
            let rc = self.sm_run(&self.none, &out, &self.at(b"ns.err"), &self.data, &[arg]);
            if rc != 0 {
                let err = slurp(&self.at(b"ns.err"));
                let why = match first_line(&err).strip_prefix(b"store-data: ") {
                    Some(w) if !w.is_empty() => w.to_vec(),
                    _ => format!("the listing exited {rc}").into_bytes(),
                };
                self.refuse(2, READ, &q(&[what, &why]));
            }
        }
        let list = slurp(&self.at(b"ns.list"));
        self.ns = lines(&list)
            .map(|l| l.split(|&c| c == b'\t').next().unwrap_or_default().to_vec())
            .filter(|n| !n.is_empty())
            .collect();
        self.kept = slurp(&self.at(b"ns.kept"));
    }

    /// sm_kept: the kept namespace's package named, nothing for another namespace.
    fn sm_kept(&self, ns: &[u8]) -> Vec<u8> {
        for l in lines(&self.kept) {
            let mut f = l.split(|&c| c == b'\t');
            if f.next() == Some(ns) {
                return q(&[b", kept by package '", f.next().unwrap_or_default(), b"'"]);
            }
        }
        Vec::new()
    }

    /// sm_preflight: every check over every namespace, writing nothing; each namespace's
    /// source list count and health kept for the copy's verify.
    fn sm_preflight(&mut self, print: bool) -> Seen {
        self.sm_driver(&self.src.clone());
        self.sm_driver(&self.dst.clone());
        self.sm_namespaces();
        let (mut blind, mut keys, mut left, mut target, mut say_lines) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut seen = Seen::new();
        let (mut total, mut m) = (0u64, 0u64);
        for ns in self.ns.clone() {
            let rc = self.sm_run(
                &self.none,
                &self.at(b"decl"),
                &self.at(b"err"),
                &self.data,
                &[&ns, b"--with-unsearched"],
            );
            if rc != 0 {
                let err = slurp(&self.at(b"err"));
                let why = match first_line(&err).strip_prefix(b"store-data: ") {
                    Some(w) if !w.is_empty() => w.to_vec(),
                    _ => b"the reader failed".to_vec(),
                };
                self.refuse(
                    2,
                    READ,
                    &q(&[
                        b"the declaration of namespace '",
                        &ns,
                        b"' cannot be read: ",
                        &why,
                    ]),
                );
            }
            let decl = slurp(&self.at(b"decl"));
            let dl: Vec<&[u8]> = lines(&decl).collect();
            let sfx = dl.get(2).copied().unwrap_or_default();
            let pat = dl.get(3).copied().unwrap_or_default();
            let pats: Vec<DocPat> = dl
                .iter()
                .skip(10)
                .filter_map(|l| {
                    let mut f = l.split(|&c| c == b'\t');
                    let f1 = f.next().unwrap_or_default();
                    let d = if f1 == b"@unsearched" {
                        f.next().unwrap_or_default()
                    } else if !f1.is_empty() && f1[0] != b'@' {
                        f1
                    } else {
                        return None;
                    };
                    (!d.is_empty()).then(|| DocPat {
                        segs: segments(d).into_iter().map(<[u8]>::to_vec).collect(),
                    })
                })
                .collect();

            let probed = self.src == b"posix";
            let rc = self.sm_list_raw(&self.at(b"list"), &self.src, &ns);
            if rc != 0 {
                self.relay_err(
                    rc,
                    READ,
                    &q(&[
                        b"the source's keys of namespace '",
                        &ns,
                        b"' cannot be listed",
                    ]),
                );
            }
            let Some(flat) = self.flat(&self.at(b"list")) else {
                self.refuse(
                    2,
                    READ,
                    &q(&[
                        b"the source's keys of namespace '",
                        &ns,
                        b"' cannot be listed: the listing is malformed",
                    ]),
                )
            };
            let raw = listed_keys(&flat);
            let many = multi(pat);
            let mut listed: Vec<&[u8]> = Vec::new();
            for k in raw.into_iter().filter(|k| !k.is_empty()) {
                if key_ok(k, sfx, many) && pattern_admits(pat, k) {
                    if !isdoc(k, &pats) {
                        keys.extend_from_slice(&q(&[
                            b"  ",
                            &ns,
                            b": '",
                            k,
                            b"' is outside the namespace's document rules\n",
                        ]));
                    }
                    listed.push(k);
                } else if !probed {
                    keys.extend_from_slice(&q(&[
                        b"  ",
                        &ns,
                        b": '",
                        k,
                        b"' is outside the key rule\n",
                    ]));
                }
            }
            let n = listed.len() as u64;

            if probed {
                let rc = self.sm_call(
                    &self.none,
                    &self.at(b"lo"),
                    b"posix",
                    b"storage.leftovers",
                    &ns,
                );
                if rc != 0 {
                    self.relay_err(
                        rc,
                        READ,
                        &q(&[
                            b"the source's posix store of namespace '",
                            &ns,
                            b"' cannot be probed",
                        ]),
                    );
                }
                let Some(lo) = self.flat(&self.at(b"lo")) else {
                    self.refuse(
                        2,
                        READ,
                        &q(&[
                            b"the source's posix store of namespace '",
                            &ns,
                            b"' cannot be probed: the answer is malformed",
                        ]),
                    )
                };
                let (l, info) = sm_leftovers(&lo, &ns);
                if let Some(l) = l {
                    left.extend_from_slice(&l);
                }
                if let Some(i) = info {
                    self.note(&i);
                }
            }

            let rc = self.sm_call(
                &self.none,
                &self.at(b"health"),
                &self.src,
                b"storage.health",
                &ns,
            );
            if rc != 0 {
                self.relay_err(
                    rc,
                    READ,
                    &q(&[
                        b"the source's storage health of namespace '",
                        &ns,
                        b"' cannot be read",
                    ]),
                );
            }
            let Some(h) = self.present(&self.at(b"health")) else {
                self.refuse(
                    2,
                    READ,
                    &q(&[
                        b"the source's storage health of namespace '",
                        &ns,
                        b"' cannot be read: the answer is malformed",
                    ]),
                )
            };
            if n == 0 && h == b"present" {
                blind.extend_from_slice(&q(&[b"  ", &ns, b"\n"]));
            }

            let rc = self.sm_call(
                &self.none,
                &self.at(b"tlist"),
                &self.dst,
                b"store.list",
                &ns,
            );
            if rc != 0 {
                self.relay_err(
                    rc,
                    READ,
                    &q(&[
                        b"the target's keys of namespace '",
                        &ns,
                        b"' cannot be listed",
                    ]),
                );
            }
            let Some(tn) = self.list_n(&self.at(b"tlist")) else {
                self.refuse(
                    2,
                    READ,
                    &q(&[
                        b"the target's keys of namespace '",
                        &ns,
                        b"' cannot be listed: the listing is malformed",
                    ]),
                )
            };
            if int(&tn) != Some(0) {
                target.extend_from_slice(&q(&[b"  ", &ns, b": ", &tn, b" keys\n"]));
            }

            // the copy reads back `<n> <h>` with read -r sl sh: the health's first line, its
            // blanks trimmed
            let hl = first_line(&h);
            let hl: Vec<u8> = hl
                .iter()
                .copied()
                .skip_while(|c| matches!(c, b' ' | b'\t'))
                .collect();
            let hl = hl
                .iter()
                .rposition(|c| !matches!(c, b' ' | b'\t'))
                .map_or(Vec::new(), |e| hl[..=e].to_vec());
            seen.insert(ns.clone(), (n.to_string().into_bytes(), hl));
            say_lines.extend_from_slice(&q(&[
                &ns,
                b": ",
                n.to_string().as_bytes(),
                b" keys to copy",
                &self.sm_kept(&ns),
                b"\n",
            ]));
            total += n;
            m += 1;
        }
        if !blind.is_empty() {
            self.refuse_with(2, READ, b"the source lists no key of a namespace whose store its storage health reads present, so it cannot be read whole", &blind);
        }
        if !keys.is_empty() {
            self.refuse_with(1, INVALID, b"the source holds keys the move cannot carry, named below; rename or remove them and run again", &keys);
        }
        if !left.is_empty() {
            self.refuse_with(1, INVALID, b"the source's posix store holds keys the move cannot carry, counted below; clear them and run again", &left);
        }
        if !target.is_empty() {
            self.refuse_with(
                1,
                b"ERR_ENTITY_EXISTS",
                b"the target already holds keys and a move never merges, counted below",
                &target,
            );
        }
        if print {
            tool::emit(&say_lines);
            say(format!("ready to copy {total} keys in {m} namespaces").as_bytes());
        }
        seen
    }

    /// sm_judge: the dump compare, its outcome read alone, and the five counts with the health
    /// presence; a failure refuses rc 2 with the diagnosis from the two dumps.
    #[expect(
        clippy::too_many_arguments,
        reason = "the judge reads the two dumps, five counts and two healths as one comparison; a struct would only rename them"
    )]
    fn sm_judge(
        &self,
        ns: &[u8],
        side: &[u8],
        sd: &[u8],
        td: &[u8],
        counts: [&[u8]; 5],
        sh: &[u8],
        th: &[u8],
        lead: &[u8],
    ) {
        let (a, b) = (std::fs::read(path_of(sd)), std::fs::read(path_of(td)));
        let cmp = match (&a, &b) {
            (Ok(x), Ok(y)) => i32::from(x != y),
            _ => 2,
        };
        let mut why: Vec<Vec<u8>> = Vec::new();
        if cmp == 1 {
            why.push(b"the dumps differ".to_vec());
        } else if cmp != 0 {
            why.push(b"the dumps cannot be compared".to_vec());
        }
        let written: &[u8] = if side == b"target" {
            b"written"
        } else {
            b"copied"
        };
        let [sl, ss, w, ts, tl] = counts;
        if sl != ss || ss != w || w != ts || ts != tl {
            why.push(q(&[
                b"the counts differ (source list ",
                sl,
                b", source scan ",
                ss,
                b", ",
                written,
                b" ",
                w,
                b", ",
                side,
                b" scan ",
                ts,
                b", ",
                side,
                b" list ",
                tl,
                b")",
            ]));
        }
        let wrong = |n: &[u8], h: &[u8]| matches!(int(n), Some(x) if (x > 0 && h != b"present") || (x == 0 && h == b"present"));
        if wrong(sl, sh) {
            why.push(q(&[
                b"the source's storage health reads the store ",
                sh,
                b" with ",
                sl,
                b" keys listed",
            ]));
        }
        if wrong(tl, th) {
            why.push(q(&[
                b"the ",
                side,
                b"'s storage health reads the store ",
                th,
                b" with ",
                tl,
                b" keys listed",
            ]));
        }
        if why.is_empty() {
            return;
        }
        let diag = match (&a, &b) {
            (Ok(x), Ok(y)) if cmp == 1 => sm_diag(x, y),
            _ => Vec::new(),
        };
        self.refuse_with(
            2,
            WRITE,
            &q(&[
                lead,
                b" of namespace '",
                ns,
                b"' fails: ",
                &why.join(&b"; "[..]),
            ]),
            &diag,
        )
    }

    fn sm_copy(&mut self) {
        let seen = self.sm_preflight(false);
        for p in [&b"written."[..], b"copied.", b"checked."] {
            remove_glob(&self.run, p);
        }
        locked(|| {
            let _ = std::fs::remove_file(path_of(&self.state_path(b"checked")));
            let _ = std::fs::remove_file(path_of(&self.state_path(b"move")));
        });
        if !write_file(
            &self.state_path(b"move"),
            &q(&[&self.src, b"\t", &self.dst, b"\n"]),
        ) {
            self.refuse(2, WRITE, SCRATCH);
        }
        for ns in &self.ns {
            if !write_file(&self.state_path(&q(&[b"written.", ns])), b"") {
                self.refuse(2, WRITE, SCRATCH);
            }
        }
        let (mut all, mut m) = (0u64, 0u64);
        for ns in self.ns.clone() {
            let (sl, sh) = seen.get(&ns).cloned().unwrap_or_default();
            let rc = self.sm_call(&self.none, &self.at(b"src"), &self.src, b"store.scan", &ns);
            if rc != 0 {
                self.relay_err(
                    rc,
                    READ,
                    &q(&[b"the source's namespace '", &ns, b"' cannot be scanned"]),
                );
            }
            let dir = self.at(b"batches");
            if !locked(|| {
                crate::sys::remove_tree(&dir) && std::fs::create_dir(path_of(&dir)).is_ok()
            }) {
                self.refuse(2, WRITE, SCRATCH);
            }
            let staged = sm_build(&slurp(&self.at(b"src")), &ns).and_then(|(n, bs)| {
                let mut files = Vec::new();
                for (i, b) in bs.into_iter().enumerate() {
                    let f = q(&[&dir, b"/", format!("{i:08}").as_bytes()]);
                    locked(|| std::fs::write(path_of(&f), &b)).ok()?;
                    files.push((f, b));
                }
                Some((n, files))
            });
            let Some((ss, files)) = staged else {
                self.refuse(
                    2,
                    READ,
                    &q(&[
                        b"the source's scan of namespace '",
                        &ns,
                        b"' is malformed or cannot be staged",
                    ]),
                )
            };
            let ss = ss.to_string().into_bytes();
            let written = self.state_path(&q(&[b"written.", &ns]));
            let mut w = 0u64;
            for (f, body) in files {
                let keys: Vec<u8> = lines(&body)
                    .filter_map(|l| l.strip_prefix(b"key="))
                    .flat_map(|k| q(&[k, b"\n"]))
                    .collect();
                let ok = locked(|| {
                    std::fs::OpenOptions::new()
                        .append(true)
                        .create(true)
                        .open(path_of(&written))
                        .and_then(|mut o| o.write_all(&keys))
                        .is_ok()
                });
                if !ok {
                    self.refuse(2, WRITE, SCRATCH);
                }
                let stopped = q(&[
                    b"copying namespace '",
                    &ns,
                    b"' stopped after ",
                    w.to_string().as_bytes(),
                    b" of ",
                    &ss,
                    b" keys were written",
                ]);
                let rc = self.sm_call(&f, &self.at(b"answer"), &self.dst, b"store.batch", &ns);
                if rc != 0 {
                    self.sm_relay(
                        rc,
                        first_line(&slurp(&self.at(b"err"))),
                        WRITE,
                        &stopped,
                        Some(2),
                    );
                }
                let a = self
                    .flat(&self.at(b"answer"))
                    .and_then(|fl| joined(after(&fl, b"actions:")));
                let Some(a) = a.filter(|a| !a.is_empty() && a.iter().all(u8::is_ascii_digit))
                else {
                    self.refuse(
                        2,
                        WRITE,
                        &q(&[&stopped, b": the target's batch answer is malformed"]),
                    )
                };
                w += num(&a);
                let _ = locked(|| std::fs::remove_file(path_of(&f)));
            }
            if !write_file(
                &self.state_path(&q(&[b"copied.", &ns])),
                format!("{w}\n").as_bytes(),
            ) {
                self.refuse(2, WRITE, SCRATCH);
            }
            let (ts, tl, th) = self.verify_reads(&self.dst.clone(), b"the target", &ns);
            let w_b = w.to_string().into_bytes();
            self.sm_judge(
                &ns,
                b"target",
                &self.at(b"src"),
                &self.at(b"dst"),
                [&sl, &ss, &w_b, &ts, &tl],
                &sh,
                &th,
                b"the copy",
            );
            for x in [&b"src"[..], b"dst"] {
                let _ = locked(|| std::fs::remove_file(path_of(&self.at(x))));
            }
            say(&q(&[
                &ns,
                b": ",
                &w_b,
                b" keys copied, dumps equal",
                &self.sm_kept(&ns),
            ]));
            all += w;
            m += 1;
        }
        say(format!("copied {all} keys in {m} namespaces").as_bytes());
    }

    /// The other side's scan into the work folder's dst file, its list count, and its health,
    /// each refused with its own lead; the scan's item count first.
    fn verify_reads(&self, driver: &[u8], who: &[u8], ns: &[u8]) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        let named = |what: &[u8]| q(&[who, what, ns, b"'"]);
        let rc = self.sm_call(&self.none, &self.at(b"dst"), driver, b"store.scan", ns);
        if rc != 0 {
            self.relay_err(
                rc,
                READ,
                &q(&[&named(b"'s namespace '"), b" cannot be scanned"]),
            );
        }
        let rc = self.sm_call(&self.none, &self.at(b"tlist"), driver, b"store.list", ns);
        if rc != 0 {
            self.relay_err(
                rc,
                READ,
                &q(&[&named(b"'s keys of namespace '"), b" cannot be listed"]),
            );
        }
        let Some(tl) = self.list_n(&self.at(b"tlist")) else {
            self.refuse(
                2,
                READ,
                &q(&[
                    &named(b"'s keys of namespace '"),
                    b" cannot be listed: the listing is malformed",
                ]),
            )
        };
        let rc = self.sm_call(
            &self.none,
            &self.at(b"health"),
            driver,
            b"storage.health",
            ns,
        );
        if rc != 0 {
            self.relay_err(
                rc,
                READ,
                &q(&[
                    &named(b"'s storage health of namespace '"),
                    b" cannot be read",
                ]),
            );
        }
        let Some(th) = self.present(&self.at(b"health")) else {
            self.refuse(
                2,
                READ,
                &q(&[
                    &named(b"'s storage health of namespace '"),
                    b" cannot be read: the answer is malformed",
                ]),
            )
        };
        let ts = sm_items(&slurp(&self.at(b"dst"))).to_string().into_bytes();
        (ts, tl, th)
    }

    fn sm_check(&mut self) {
        self.sm_driver(&self.src.clone());
        if self.moved_from() != self.src {
            self.refuse(
                1,
                INVALID,
                &q(&[
                    b"this run holds no copy from '",
                    &self.src,
                    b"'; run store-move copy in the same run first",
                ]),
            );
        }
        if self.sm_configured(&self.src.clone()) {
            self.refuse(
                1,
                INVALID,
                &q(&[
                    b"the configured driver is still the source '",
                    &self.src,
                    b"'; switch the storage driver before the check",
                ]),
            );
        }
        self.sm_namespaces();
        remove_glob(&self.run, b"checked.");
        locked(|| std::fs::remove_file(path_of(&self.state_path(b"checked")))).ok();
        let (mut all, mut m) = (0u64, 0u64);
        for ns in self.ns.clone() {
            let w = self.sm_state(&q(&[b"copied.", &ns]));
            if w.is_empty() {
                self.refuse(
                    1,
                    INVALID,
                    &q(&[
                        b"this run holds no copy of namespace '",
                        &ns,
                        b"'; run store-move copy in the same run first",
                    ]),
                );
            }
            let rc = self.sm_call(&self.none, &self.at(b"src"), &self.src, b"store.scan", &ns);
            if rc != 0 {
                self.relay_err(
                    rc,
                    READ,
                    &q(&[b"the source's namespace '", &ns, b"' cannot be scanned"]),
                );
            }
            let rc = self.sm_call(&self.none, &self.at(b"list"), &self.src, b"store.list", &ns);
            if rc != 0 {
                self.relay_err(
                    rc,
                    READ,
                    &q(&[
                        b"the source's keys of namespace '",
                        &ns,
                        b"' cannot be listed",
                    ]),
                );
            }
            let Some(sl) = self.list_n(&self.at(b"list")) else {
                self.refuse(
                    2,
                    READ,
                    &q(&[
                        b"the source's keys of namespace '",
                        &ns,
                        b"' cannot be listed: the listing is malformed",
                    ]),
                )
            };
            let rc = self.sm_call(
                &self.none,
                &self.at(b"health"),
                &self.src,
                b"storage.health",
                &ns,
            );
            if rc != 0 {
                self.relay_err(
                    rc,
                    READ,
                    &q(&[
                        b"the source's storage health of namespace '",
                        &ns,
                        b"' cannot be read",
                    ]),
                );
            }
            let Some(sh) = self.present(&self.at(b"health")) else {
                self.refuse(
                    2,
                    READ,
                    &q(&[
                        b"the source's storage health of namespace '",
                        &ns,
                        b"' cannot be read: the answer is malformed",
                    ]),
                )
            };
            let (ts, tl, th) = self.verify_reads(b"", b"the configured driver", &ns);
            let ss = sm_items(&slurp(&self.at(b"src"))).to_string().into_bytes();
            self.sm_judge(
                &ns,
                b"configured driver",
                &self.at(b"src"),
                &self.at(b"dst"),
                [&sl, &ss, &w, &ts, &tl],
                &sh,
                &th,
                b"the check",
            );
            let to = self.state_path(&q(&[b"checked.", &ns]));
            if !locked(|| crate::sys::move_entry(&self.at(b"src"), &to)) {
                self.refuse(2, WRITE, SCRATCH);
            }
            let _ = locked(|| std::fs::remove_file(path_of(&self.at(b"dst"))));
            say(&q(&[
                &ns,
                b": ",
                &ss,
                b" keys, dumps equal through the configured driver",
                &self.sm_kept(&ns),
            ]));
            all += num(&ss);
            m += 1;
        }
        if !write_file(&self.state_path(b"checked"), &q(&[&self.src, b"\n"])) {
            self.refuse(2, WRITE, SCRATCH);
        }
        say(format!("checked {all} keys in {m} namespaces").as_bytes());
    }

    /// sm_clear: one store-clear call, its stdout count, a refusal re-framed with its rc and
    /// code kept.
    fn sm_clear(
        &self,
        cmd: &[u8],
        driver: &[u8],
        ns: &[u8],
        file: Option<&[u8]>,
        lead: &[u8],
    ) -> Vec<u8> {
        let flag = q(&[b"--driver=", driver]);
        let mut args: Vec<&[u8]> = vec![cmd, &flag, ns];
        if let Some(f) = file {
            args.push(f);
        }
        let rc = self.sm_run(
            &self.none,
            &self.at(b"cleared"),
            &self.at(b"err"),
            &self.clear,
            &args,
        );
        if rc != 0 {
            self.relay_err(rc, WRITE, lead);
        }
        first_line(&slurp(&self.at(b"cleared"))).to_vec()
    }

    /// The run's written key files in the glob's order.
    fn written_files(&self) -> Vec<Vec<u8>> {
        let mut v: Vec<Vec<u8>> = crate::sys::names(&self.run)
            .unwrap_or_default()
            .into_iter()
            .filter(|n| n.starts_with(b"written."))
            .collect();
        v.sort();
        v.into_iter()
            .filter(|n| is_file(&self.state_path(n)))
            .collect()
    }

    fn sm_unwind(&mut self) {
        let passed = self.sm_state(b"checked");
        if !passed.is_empty() {
            self.refuse(1, INVALID, &q(&[b"this run holds a passed check of the source '", &passed, b"', so the configured driver holds the record; finish the old copy step with store-move retire instead"]));
        }
        let m = self.sm_state(b"move");
        let target = m.split(|&c| c == b'\t').nth(1).unwrap_or_default().to_vec();
        if !self.written_files().is_empty() && target != self.dst {
            let t: &[u8] = if target.is_empty() {
                b"an unknown driver"
            } else {
                &target
            };
            self.refuse(
                1,
                INVALID,
                &q(&[
                    b"this run wrote into '",
                    t,
                    b"', not '",
                    &self.dst,
                    b"'; unwind the run's own target",
                ]),
            );
        }
        self.sm_driver(&self.dst.clone());
        let (mut all, mut n_ns) = (0u64, 0u64);
        for f in self.written_files() {
            let ns = f[b"written.".len()..].to_vec();
            let path = self.state_path(&f);
            let n = self.sm_clear(
                b"keys",
                &self.dst,
                &ns,
                Some(&path),
                &q(&[b"unwinding namespace '", &ns, b"' stopped"]),
            );
            let _ = locked(|| std::fs::remove_file(path_of(&path)));
            say(&q(&[&ns, b": ", &n, b" keys unwound"]));
            all += num(&n);
            n_ns += 1;
        }
        for p in [&b"copied."[..], b"checked."] {
            remove_glob(&self.run, p);
        }
        locked(|| {
            let _ = std::fs::remove_file(path_of(&self.state_path(b"checked")));
            let _ = std::fs::remove_file(path_of(&self.state_path(b"move")));
        });
        say(format!("unwound {all} keys in {n_ns} namespaces").as_bytes());
    }

    fn sm_retire(&mut self) {
        self.sm_driver(&self.src.clone());
        if self.rescan {
            if self.moved_from() != self.src {
                self.refuse(
                    1,
                    INVALID,
                    &q(&[
                        b"this run holds no copy from '",
                        &self.src,
                        b"'; run store-move copy in the same run first",
                    ]),
                );
            }
        } else if self.sm_state(b"checked") != self.src {
            self.refuse(
                1,
                INVALID,
                &q(&[
                    b"this run holds no passed check of the source '",
                    &self.src,
                    b"'; run store-move check first",
                ]),
            );
        }
        if self.sm_configured(&self.src.clone()) {
            self.refuse(
                1,
                INVALID,
                &q(&[
                    b"the configured driver is still the source '",
                    &self.src,
                    b"', so its records stay",
                ]),
            );
        }
        self.sm_namespaces();
        let backups = q(&[&self.ws, b"/.contexture/backups"]);
        if self.rescan {
            remove_glob(&self.run, b"checked.");
            locked(|| std::fs::remove_file(path_of(&self.state_path(b"checked")))).ok();
            for ns in self.ns.clone() {
                let to = self.state_path(&q(&[b"checked.", &ns]));
                let kept = q(&[&backups, b"/move-", &self.stamp, b"/", &ns, b"/scan"]);
                if !self.stamp.is_empty() && is_file(&kept) {
                    if !locked(|| cp(&kept, &to)) {
                        self.refuse(2, WRITE, SCRATCH);
                    }
                } else {
                    let rc = self.sm_call(&self.none, &to, &self.src, b"store.scan", &ns);
                    if rc != 0 {
                        self.relay_err(
                            rc,
                            READ,
                            &q(&[b"the source's namespace '", &ns, b"' cannot be scanned"]),
                        );
                    }
                }
            }
        }
        for ns in &self.ns {
            if !is_file(&self.state_path(&q(&[b"checked.", ns]))) {
                self.refuse(
                    1,
                    INVALID,
                    &q(&[
                        b"this run holds no passed check of namespace '",
                        ns,
                        b"'; run store-move check first",
                    ]),
                );
            }
        }
        remove_glob(&self.run, b"written.");
        let mut counts: Vec<usize> = Vec::new();
        for ns in &self.ns {
            counts.push(sm_items(&slurp(&self.state_path(&q(&[b"checked.", ns])))));
        }
        let total: usize = counts.iter().sum();
        let mut stamp: Vec<u8> = Vec::new();
        if self.answer == b"backup" && total > 0 {
            let fresh = self.stamp.is_empty();
            stamp = if fresh {
                q(&[
                    &crate::sys::local_time("%Y%m%d-%H%M%S"),
                    b"-",
                    std::process::id().to_string().as_bytes(),
                ])
            } else {
                self.stamp.clone()
            };
            let bk = q(&[&backups, b"/move-", &stamp]);
            let made = locked(|| {
                mkdir_p(&backups)
                    && ((!fresh && is_dir(&bk)) || std::fs::create_dir(path_of(&bk)).is_ok())
            });
            if !made {
                self.refuse(
                    2,
                    WRITE,
                    b"the move's backup folder cannot be made in the drawer",
                );
            }
            for (ns, n) in self.ns.iter().zip(&counts) {
                let d = q(&[&bk, b"/", ns]);
                let ok = locked(|| {
                    ((!fresh && is_dir(&d)) || std::fs::create_dir(path_of(&d)).is_ok())
                        && cp(
                            &self.state_path(&q(&[b"checked.", ns])),
                            &q(&[&d, b"/scan"]),
                        )
                        && std::fs::write(path_of(&q(&[&d, b"/count"])), format!("{n}\n")).is_ok()
                });
                if !ok {
                    self.refuse(
                        2,
                        WRITE,
                        &q(&[
                            b"the move's backup of namespace '",
                            ns,
                            b"' cannot be written; nothing was retired",
                        ]),
                    );
                }
            }
        }
        let (mut all, mut m) = (0u64, 0u64);
        for ns in self.ns.clone() {
            let doomed = self.at(b"doomed");
            let keys = sm_dump_keys(&slurp(&self.state_path(&q(&[b"checked.", &ns]))));
            if locked(|| std::fs::write(path_of(&doomed), keys)).is_err() {
                self.refuse(2, WRITE, SCRATCH);
            }
            let lead = q(&[b"retiring namespace '", &ns, b"' of the source stopped"]);
            let gone = self.sm_clear(b"keys", &self.src, &ns, Some(&doomed), &lead);
            let left = self.sm_clear(b"count", &self.src, &ns, None, &lead);
            if int(&left) != Some(0) {
                self.refuse(
                    2,
                    WRITE,
                    &q(&[
                        b"namespace '",
                        &ns,
                        b"' of the source still lists ",
                        &left,
                        b" keys the check did not see; they stay",
                    ]),
                );
            }
            say(&q(&[
                &ns,
                b": ",
                &gone,
                b" keys retired",
                &self.sm_kept(&ns),
            ]));
            all += num(&gone);
            m += 1;
        }
        for p in [&b"checked."[..], b"copied."] {
            remove_glob(&self.run, p);
        }
        locked(|| {
            let _ = std::fs::remove_file(path_of(&self.state_path(b"checked")));
            let _ = std::fs::remove_file(path_of(&self.state_path(b"move")));
        });
        let tail: Vec<u8> = if !stamp.is_empty() {
            q(&[b"backup stamped ", &stamp])
        } else if self.answer == b"backup" {
            b"nothing to back up".to_vec()
        } else {
            b"no backup kept".to_vec()
        };
        say(&q(&[
            format!("retired {all} keys in {m} namespaces, ").as_bytes(),
            &tail,
        ]));
    }
}

/// cp <from> <to>: the bytes copied into a new or truncated file.
fn cp(from: &[u8], to: &[u8]) -> bool {
    std::fs::read(path_of(from))
        .and_then(|b| std::fs::write(path_of(to), b))
        .is_ok()
}

/// A stamp the caller gives: YYYYmmdd-HHMMSS-<pid>, the pid opening with 1 to 9.
fn stamp_ok(s: &[u8]) -> bool {
    s.len() > 16
        && s[..8].iter().all(u8::is_ascii_digit)
        && s[8] == b'-'
        && s[9..15].iter().all(u8::is_ascii_digit)
        && s[15] == b'-'
        && (b'1'..=b'9').contains(&s[16])
        && s[16..].iter().all(u8::is_ascii_digit)
}

fn name_ok(n: &[u8]) -> bool {
    n.first().is_some_and(u8::is_ascii_alphanumeric)
        && n.iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
}

/// Contract 6's format gate: the storage move refuses a workspace at record format 2 or above
/// until its rework, and any unreadable or malformed configuration keeps its own refusal. The
/// drawer folder is the workspace's `.contexture`.
///
/// # Errors
///
/// Returns the refusal's exit code, contract code, and message.
pub fn format_refusal(drawer: &[u8]) -> Result<(), (i32, &'static str, Vec<u8>)> {
    match crate::drawer::format(drawer) {
        Ok(format) if format >= 2 => Err((
            1,
            "ERR_INVALID_TRANSITION",
            q(&[
                b"the storage move does not move a workspace at record format ",
                format.to_string().as_bytes(),
                b" until its rework",
            ]),
        )),
        Ok(_) => Ok(()),
        Err(e) => Err((e.rc(), e.code(), e.message())),
    }
}

/// The store-move entry: preflight, copy, check, unwind, or retire, each against the driver
/// and namespace it names.
pub fn main(argv0: &OsString, args: &[OsString]) -> i32 {
    let a: Vec<Vec<u8>> = args.iter().map(|s| os_bytes(s)).collect();
    let cmd = a.first().cloned().unwrap_or_default();
    let label = q(&[b"store-move ", &cmd]);
    let takes = |what: &[u8]| -> ! { refuse_as(&label, 1, INVALID, &q(&[b"takes ", what]), b"") };
    let mut rest: Vec<Vec<u8>> = a.iter().skip(1).cloned().collect();
    let mut sm = Sm {
        label: label.clone(),
        cmd: cmd.clone(),
        src: Vec::new(),
        dst: Vec::new(),
        answer: Vec::new(),
        stamp: Vec::new(),
        rescan: false,
        resolver: Vec::new(),
        data: Vec::new(),
        clear: Vec::new(),
        ws: Vec::new(),
        run: Vec::new(),
        work: Vec::new(),
        none: Vec::new(),
        ns: Vec::new(),
        kept: Vec::new(),
    };
    match cmd.as_slice() {
        b"preflight" | b"copy" => {
            if rest.len() != 2 {
                takes(b"<source> <target>");
            }
            sm.src = rest[0].clone();
            sm.dst = rest[1].clone();
        }
        b"check" => {
            if rest.len() != 1 {
                takes(b"<source>");
            }
            sm.src = rest[0].clone();
        }
        b"unwind" => {
            if rest.len() != 1 {
                takes(b"<target>");
            }
            sm.dst = rest[0].clone();
        }
        b"retire" => {
            let n = rest.len();
            let probe = q(&[
                n.to_string().as_bytes(),
                b":",
                rest.get(2).map_or(b"", |x| x),
                b":",
                rest.get(3).map_or(b"", |x| x),
            ]);
            if probe == b"3:--rescan:" {
                sm.rescan = true;
                rest.truncate(2);
            } else if n == 4 && probe.starts_with(b"4:") && probe.ends_with(b":--rescan") {
                sm.rescan = true;
                rest.truncate(3);
            }
            if rest.len() != 2 && rest.len() != 3 {
                takes(b"<source> <backup|delete> [<stamp>] [--rescan]");
            }
            sm.src = rest[0].clone();
            sm.answer = rest[1].clone();
            sm.stamp = rest.get(2).cloned().unwrap_or_default();
            if sm.answer != b"backup" && sm.answer != b"delete" {
                sm.refuse(
                    1,
                    INVALID,
                    &q(&[b"the answer is backup or delete, not '", &sm.answer, b"'"]),
                );
            }
            if sm.rescan && sm.answer != b"backup" {
                sm.refuse(1, INVALID, b"--rescan retires a source no passed check covers, so it keeps a backup: the answer is backup");
            }
            if rest.len() == 3 && !stamp_ok(&sm.stamp) {
                sm.refuse(
                    1,
                    INVALID,
                    &q(&[
                        b"malformed stamp '",
                        &sm.stamp,
                        b"' (YYYYmmdd-HHMMSS-<pid>)",
                    ]),
                );
            }
        }
        b"" => refuse_as(
            b"store-move",
            1,
            INVALID,
            b"takes a command: preflight, copy, check, unwind, or retire",
            b"",
        ),
        _ => refuse_as(
            b"store-move",
            1,
            INVALID,
            &q(&[
                b"unknown command '",
                &cmd,
                b"' (preflight, copy, check, unwind, or retire)",
            ]),
            b"",
        ),
    }
    let named_src = matches!(
        cmd.as_slice(),
        b"preflight" | b"copy" | b"check" | b"retire"
    );
    let named_dst = matches!(cmd.as_slice(), b"preflight" | b"copy" | b"unwind");
    for (on, n) in [(named_src, &sm.src), (named_dst, &sm.dst)] {
        if on && !name_ok(n) {
            sm.refuse(1, INVALID, &q(&[b"malformed driver name '", n, b"'"]));
        }
    }
    if named_src && named_dst && sm.src == sm.dst {
        sm.refuse(
            1,
            INVALID,
            &q(&[b"the source and the target are both '", &sm.src, b"'"]),
        );
    }
    let mut vars: Vec<Vec<u8>> = std::env::vars_os()
        .map(|(k, _)| os_bytes(&k))
        .filter(|k| {
            k.strip_prefix(b"CTX_STORAGE_")
                .is_some_and(|t| t.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'_'))
        })
        .collect();
    vars.sort();
    vars.dedup();
    vars.retain(|v| v != b"CTX_STORAGE_MOVE");
    if !vars.is_empty() {
        sm.refuse(1, INVALID, &q(&[b"the environment sets ", &vars.join(&b", "[..]), b"; a storage variable other than the move's token can point a driver elsewhere, so unset it and run again"]));
    }

    let Some(home) = tool::home(argv0) else {
        sm.refuse(2, NOT_FOUND, b"the storage core cannot be located")
    };
    sm.resolver = placed(&q(&[&home, b"/driver-resolver"]));
    sm.data = placed(&q(&[&home, b"/store-data"]));
    sm.clear = placed(&q(&[&home, b"/store-clear"]));
    if ![&sm.resolver, &sm.data, &sm.clear]
        .iter()
        .all(|p| searchable(p))
    {
        sm.refuse(2, NOT_FOUND, b"the storage core resolver is not installed");
    }
    let Some(ws) = tool::workspace() else {
        sm.refuse(2, READ, b"no workspace drawer above the working folder")
    };
    let Some(ws) = tool::enter(&ws).filter(|w| std::env::set_current_dir(path_of(w)).is_ok())
    else {
        sm.refuse(2, READ, b"the workspace root cannot be entered")
    };
    std::env::set_var("PWD", path_of(&ws));
    sm.ws = ws;
    tool::arm();

    // Contract 6: a workspace at record format 2 or above refuses the storage move until its
    // rework, before any key, backup, or scratch folder is touched.
    if let Err((rc, code, msg)) = format_refusal(&q(&[&sm.ws, b"/.contexture"])) {
        sm.refuse(rc, code.as_bytes(), &msg);
    }

    let mut run = env_bytes("CTX_SCRATCH_ROOT");
    if run.is_empty() {
        run = q(&[&sm.ws, b"/.contexture/tmp/store-move"]);
    }
    let Some(run) = ((is_dir(&run) || mkdir_p(&run)) && writable(&run))
        .then(|| tool::enter(&run))
        .flatten()
    else {
        sm.refuse(2, WRITE, SCRATCH)
    };
    sm.run = run;
    {
        let mut h = tool::held();
        match crate::sys::mktemp_dir(&q(&[&sm.run, b"/work."])) {
            Some(w) => {
                h.hold(&w);
                sm.work = w;
            }
            None => {
                drop(h);
                sm.refuse(2, WRITE, SCRATCH);
            }
        }
    }
    match empty_input(&sm.work) {
        Some(p) => sm.none = p,
        None => sm.refuse(2, WRITE, SCRATCH),
    }
    match sm.cmd.as_slice() {
        b"preflight" => {
            sm.sm_preflight(true);
        }
        b"copy" => sm.sm_copy(),
        b"check" => sm.sm_check(),
        b"unwind" => sm.sm_unwind(),
        _ => sm.sm_retire(),
    }
    tool::exit(0)
}

#[cfg(test)]
mod tests {
    use super::{
        empty_input, isdoc, sm_build, sm_diag, sm_dump_keys, sm_items, sm_leftovers, DocPat,
    };

    fn scan(items: &[(&str, &str)]) -> Vec<u8> {
        let body: Vec<String> = items
            .iter()
            .map(|(k, v)| format!("{{\"key\":\"{k}\",\"value_b64\":\"{v}\"}}"))
            .collect();
        format!("{{\"namespace\":\"ns\",\"items\":[{}]}}\n", body.join(",")).into_bytes()
    }

    #[test]
    fn builds_the_batches_from_the_scan_line() {
        let (n, b) = sm_build(&scan(&[("a/1", "b25lCg=="), ("a/2", "")]), b"ns").unwrap();
        assert_eq!(n, 2);
        assert_eq!(
            b,
            vec![
                b"action=put\nkey=a/1\nvalue_b64=b25lCg==\naction=put\nkey=a/2\nvalue_b64=\n"
                    .to_vec()
            ]
        );
        assert_eq!(
            sm_build(b"{\"namespace\":\"ns\",\"items\":[]}\n", b"ns"),
            Some((0, Vec::new()))
        );
        assert_eq!(
            sm_build(b"{\"namespace\":\"other\",\"items\":[]}\n", b"ns"),
            None
        );
        assert_eq!(
            sm_build(b"{\"namespace\":\"ns\",\"items\":[]}\n\n", b"ns"),
            None
        );
        assert_eq!(sm_build(b"", b"ns"), None);
        let mut bad = scan(&[("a/1", "eA==")]);
        bad.truncate(bad.len() - 3);
        assert_eq!(sm_build(&bad, b"ns"), None);
    }

    #[test]
    fn bounds_a_batch_by_count_and_by_decoded_bytes() {
        let many: Vec<(String, &str)> = (0..401).map(|i| (format!("k/{i}"), "eA==")).collect();
        let items: Vec<(&str, &str)> = many.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        let (n, b) = sm_build(&scan(&items), b"ns").unwrap();
        assert_eq!((n, b.len()), (401, 3));
        let big = "A".repeat((8 * 1024 * 1024 / 3 + 1) * 4);
        let (_, b) = sm_build(
            &scan(&[("a/1", "eA=="), ("a/2", &big), ("a/3", "eA==")]),
            b"ns",
        )
        .unwrap();
        assert_eq!(b.len(), 3);
    }

    #[test]
    fn counts_and_names_the_dumped_keys() {
        let d = scan(&[("a/1", "eA=="), ("b/2", "")]);
        assert_eq!(sm_items(&d), 2);
        assert_eq!(sm_dump_keys(&d), b"a/1\nb/2\n");
    }

    #[test]
    fn diagnoses_each_key_sorted() {
        let s = scan(&[("b", "eA=="), ("a", "eQ=="), ("c", "eA==")]);
        let t = scan(&[("a", "eA=="), ("b", "eA=="), ("d", "")]);
        assert_eq!(
            sm_diag(&s, &t),
            b"  a: the value differs\n  c: missing in the target\n  d: extra in the target\n"
        );
    }

    #[test]
    fn holds_keys_to_the_document_patterns() {
        let p = |s: &str| DocPat {
            segs: s.split('/').map(|x| x.as_bytes().to_vec()).collect(),
        };
        assert!(isdoc(b"any/thing", &[]));
        let pats = [
            p("<unit>/state"),
            p("<unit>/lanes/<lane>/report"),
            p("docs/<rest...>"),
        ];
        assert!(isdoc(b"u1/state", &pats));
        assert!(isdoc(b"u1/lanes/l1/report", &pats));
        assert!(isdoc(b"docs/a/b/c", &pats));
        assert!(!isdoc(b"u1/other", &pats));
        assert!(!isdoc(b"u1/lanes/l1/x", &pats));
        assert!(!isdoc(b"docs", &pats));
    }

    #[test]
    fn reads_the_leftovers_into_the_refusal_and_the_note() {
        let flat = b"root.kinds.refused_keys.count:1\nroot.kinds.refused_keys.bytes:1\nroot.kinds.stray_files.count:2\nroot.kinds.stray_files.bytes:7\nfallback.kinds.stray_files.count:1\nfallback.kinds.stray_files.bytes:3\nroot.kinds.temps.count:0\n";
        let (left, note) = sm_leftovers(flat, b"unit");
        assert_eq!(left.unwrap(), b"  unit: refused keys 1, keys outside the document rules 0; preview the sweep with ctx unit migrate --sweep --dry-run --all\n");
        assert_eq!(note.unwrap(), b"unit: the source's posix store also holds stray_files 3 (10 bytes) beside its records; the move leaves them in place");
        assert_eq!(
            sm_leftovers(b"root.kinds.temps.count:0\n", b"x"),
            (None, None)
        );
    }

    #[test]
    fn the_empty_input_is_a_real_empty_file() {
        let dir = std::env::temp_dir().join(format!("ctx-mover-empty-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let work = crate::sys::os_bytes(dir.as_os_str());
        let p = empty_input(&work).expect("the empty input file is made");
        let m = std::fs::metadata(dir.join("none")).unwrap();
        assert!(
            m.is_file(),
            "the probe path is a real file, never a device or a missing path"
        );
        assert_eq!(m.len(), 0);
        assert_eq!(std::fs::read(dir.join("none")).unwrap(), b"");
        assert_eq!(p, crate::sys::q(&[&work, b"/none"]));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
