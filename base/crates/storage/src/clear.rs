//! store-clear: the storage core's private key counter and deleter, answering the shell tool's
//! calling convention byte for byte. It reaches one named namespace through the core resolver,
//! the namespace passed as the store function's argument, so every dispatch gate applies.
//!
//!   store-clear count `[--driver=<name>]` `<namespace>`            the keys listed, one line
//!   store-clear namespace `[--driver=<name>]` `<namespace>`        deletes every listed key
//!   store-clear keys `[--driver=<name>]` `<namespace>` `<key file>`  deletes each named key still listed
//!
//! The deletes go in store.batch calls of at most 200 delete actions, staged before the first
//! is sent; a key the namespace no longer lists is skipped. A refusal is one stderr line,
//! `store-clear <command>: error: <message> (<CODE>)`: rc 1 a bad argument, a failed listing
//! or batch keeping its own rc and code; rc 129, 130, 143 on a hangup, interrupt, or
//! termination, the resolver call in flight stopped first.

use std::collections::HashSet;
use std::ffi::OsString;
use std::process::Command;

use crate::flags;
use crate::json::{flatten, lines, listed_keys};
use crate::keyrule::namespace_ok;
use crate::sys::{
    env_bytes, is_dir, is_file, mkdir_p, os_bytes, path_of, placed, q, readable, searchable,
    writable,
};
use crate::tool::{self, first_line, locked, relay_parse, run_files, say, slurp};

const BATCH: usize = 200;
const INVALID: &[u8] = b"ERR_INVALID_ARGUMENT";
const READ: &[u8] = b"ERR_STORAGE_READ";
const WRITE: &[u8] = b"ERR_STORAGE_WRITE";

struct Sc {
    label: Vec<u8>,
    cmd: Vec<u8>,
    driver: Vec<u8>,
    ns: Vec<u8>,
    ws: Vec<u8>,
    resolver: Vec<u8>,
    scratch: Vec<u8>,
}

/// sc_refuse: the one refusal line, the scratch removed, then rc.
fn sc_refuse(label: &[u8], rc: i32, code: &[u8], msg: &[u8]) -> ! {
    tool::refuse(label, crate::fail::Refusal::new(rc, code, msg))
}

impl Sc {
    fn refuse(&self, rc: i32, code: &[u8], msg: &[u8]) -> ! {
        sc_refuse(&self.label, rc, code, msg)
    }

    fn need(&self) -> ! {
        let m: &[u8] = if self.cmd == b"keys" {
            b"takes [--driver=<name>] <namespace> <key file>"
        } else {
            b"takes [--driver=<name>] <namespace>"
        };
        self.refuse(1, INVALID, m)
    }

    fn at(&self, name: &str) -> Vec<u8> {
        q(&[&self.scratch, b"/", name.as_bytes()])
    }

    /// sc_call: one resolver call from the workspace root with CTX_DIR unset and CTX_ROOT the
    /// root, the caller's environment otherwise passed through.
    fn sc_call(&self, input: &[u8], out: &[u8], err: &[u8], func: &[u8]) -> i32 {
        let mut c = Command::new(path_of(&self.resolver));
        if !self.driver.is_empty() {
            c.arg(path_of(&q(&[b"--driver=", &self.driver])));
        }
        c.arg(path_of(func)).arg(path_of(&self.ns));
        c.env_remove("CTX_DIR")
            .env("CTX_ROOT", path_of(&self.ws))
            .env("PWD", path_of(&self.ws))
            .env("LC_ALL", "C");
        c.current_dir(path_of(&self.ws));
        run_files(&mut c, input, out, err)
    }

    /// sc_relay: the refusal re-framed from the resolver's one line, its message and code kept,
    /// its rc 1 or 2 kept.
    fn sc_relay(&self, rc: i32, err: &[u8], default: &[u8], lead: &[u8]) -> ! {
        let (mut msg, code) = relay_parse(first_line(&slurp(err)));
        if msg.is_empty() {
            msg = format!("the resolver exited {rc}").into_bytes();
        }
        let code = code.unwrap_or_else(|| default.to_vec());
        self.refuse(if rc == 1 { 1 } else { 2 }, &code, &q(&[lead, b": ", &msg]))
    }
}

/// The store-clear entry: count, namespace, or keys, each through the core resolver under
/// the namespace it names.
pub fn main(argv0: &OsString, args: &[OsString]) -> i32 {
    let a: Vec<Vec<u8>> = args.iter().map(|s| os_bytes(s)).collect();
    let cmd = a.first().cloned().unwrap_or_default();
    match cmd.as_slice() {
        b"count" | b"namespace" | b"keys" => {}
        b"" => sc_refuse(
            b"store-clear",
            1,
            INVALID,
            b"takes a command: count, namespace, or keys",
        ),
        _ => sc_refuse(
            b"store-clear",
            1,
            INVALID,
            &q(&[b"unknown command '", &cmd, b"' (count, namespace, or keys)"]),
        ),
    }
    let mut sc = Sc {
        label: q(&[b"store-clear ", &cmd]),
        cmd,
        driver: Vec::new(),
        ns: Vec::new(),
        ws: Vec::new(),
        resolver: Vec::new(),
        scratch: Vec::new(),
    };
    let mut keys: Vec<u8> = Vec::new();
    for x in &a[1..] {
        match flags::classify(x) {
            flags::Kind::Flag {
                name: b"driver",
                value: Some(d),
            } => {
                if !sc.driver.is_empty() {
                    sc.refuse(1, INVALID, b"--driver is given twice");
                }
                sc.driver = d.to_vec();
                if sc.driver.is_empty() {
                    sc.refuse(1, INVALID, b"--driver names no driver");
                }
            }
            flags::Kind::Word(w) => {
                if sc.ns.is_empty() {
                    sc.ns = w.to_vec();
                } else if sc.cmd == b"keys" && keys.is_empty() {
                    keys = w.to_vec();
                } else {
                    sc.need();
                }
            }
            flags::Kind::Short(_) | flags::Kind::Flag { .. } => {
                sc.refuse(1, INVALID, &q(&[b"unknown option '", x, b"'"]));
            }
        }
    }
    if sc.ns.is_empty() || (sc.cmd == b"keys" && keys.is_empty()) {
        sc.need();
    }
    if !namespace_ok(&sc.ns) {
        sc.refuse(1, INVALID, &q(&[b"malformed namespace '", &sc.ns, b"'"]));
    }
    if !keys.is_empty() && (!is_file(&keys) || !readable(&keys)) {
        sc.refuse(1, INVALID, b"the key file cannot be read");
    }

    let Some(home) = tool::home(argv0) else {
        sc.refuse(
            2,
            b"ERR_DRIVER_NOT_FOUND",
            b"the storage core cannot be located",
        )
    };
    sc.resolver = placed(&q(&[&home, b"/driver-resolver"]));
    if !searchable(&sc.resolver) {
        sc.refuse(
            2,
            b"ERR_DRIVER_NOT_FOUND",
            b"the storage core resolver is not installed",
        );
    }
    let Some(ws) = tool::workspace() else {
        sc.refuse(2, READ, b"no workspace drawer above the working folder")
    };
    let Some(ws) = tool::enter(&ws) else {
        sc.refuse(2, READ, b"the workspace root cannot be entered")
    };
    sc.ws = ws;
    tool::arm();

    let given = env_bytes("CTX_SCRATCH_ROOT");
    let usable = !given.is_empty() && (is_dir(&given) || mkdir_p(&given)) && writable(&given);
    let tmp = if usable {
        given
    } else {
        let t = q(&[&sc.ws, b"/.contexture/tmp"]);
        mkdir_p(&t);
        t
    };
    {
        let mut h = tool::held();
        match crate::sys::mktemp_dir(&q(&[&tmp, b"/store-clear."])) {
            Some(s) => {
                h.hold(&s);
                sc.scratch = s;
            }
            None => {
                drop(h);
                sc.refuse(2, WRITE, b"the scratch folder cannot be made in the drawer");
            }
        }
    }

    // the listing: every key the namespace lists, in the payload escape
    let none = sc.at("none");
    let _ = locked(|| std::fs::File::create(path_of(&none)));
    let rc = sc.sc_call(
        &none,
        &sc.at("list.json"),
        &sc.at("list.err"),
        b"store.list",
    );
    if rc != 0 {
        sc.sc_relay(
            rc,
            &sc.at("list.err"),
            READ,
            &q(&[b"the keys of namespace '", &sc.ns, b"' cannot be listed"]),
        );
    }
    let Ok(flat) = flatten(&slurp(&sc.at("list.json"))) else {
        sc.refuse(
            2,
            READ,
            &q(&[
                b"the keys of namespace '",
                &sc.ns,
                b"' cannot be listed: the listing is malformed",
            ]),
        )
    };
    let live = listed_keys(&flat);
    if sc.cmd == b"count" {
        say(live.len().to_string().as_bytes());
        tool::exit(0);
    }

    let named = if sc.cmd == b"keys" {
        let Ok(named) = std::fs::read(path_of(&keys)) else {
            sc.refuse(2, WRITE, b"the keys to delete cannot be staged")
        };
        named
    } else {
        Vec::new()
    };
    let doomed: Vec<&[u8]> = if sc.cmd == b"keys" {
        let set: HashSet<&[u8]> = live.iter().copied().collect();
        let mut seen: HashSet<&[u8]> = HashSet::new();
        lines(&named)
            .filter(|k| set.contains(k) && seen.insert(k))
            .collect()
    } else {
        live.clone()
    };

    // the batches: at most 200 delete actions each, staged before the first is sent
    let dir = sc.at("batches");
    if locked(|| std::fs::create_dir(path_of(&dir))).is_err() {
        sc.refuse(2, WRITE, b"the batches cannot be staged");
    }
    let mut files: Vec<(Vec<u8>, usize)> = Vec::new();
    for (b, chunk) in doomed.chunks(BATCH).enumerate() {
        let f = q(&[&dir, b"/", format!("{b:08}").as_bytes()]);
        let body: Vec<u8> = chunk
            .iter()
            .flat_map(|k| q(&[b"action=delete\nkey=", k, b"\n"]))
            .collect();
        if locked(|| std::fs::write(path_of(&f), body)).is_err() {
            sc.refuse(2, WRITE, b"the batches cannot be staged");
        }
        files.push((f, chunk.len()));
    }
    let total = doomed.len();
    let mut done = 0;
    for (f, n) in files {
        let rc = sc.sc_call(&f, &sc.at("batch.out"), &sc.at("batch.err"), b"store.batch");
        if rc != 0 {
            let lead = q(&[
                b"deleting the keys of namespace '",
                &sc.ns,
                format!("' stopped after {done} of {total} keys").as_bytes(),
            ]);
            sc.sc_relay(rc, &sc.at("batch.err"), WRITE, &lead);
        }
        done += n;
        let _ = locked(|| std::fs::remove_file(path_of(&f)));
    }
    say(done.to_string().as_bytes());
    tool::exit(0)
}
