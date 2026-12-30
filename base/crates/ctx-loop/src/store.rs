//! The loop's storage layer: the namespace, the storage opened for the workspace, and the edge
//! option values one app read once. Every call goes through the opened front door in process:
//! no process is started for the file driver and no environment value is read per call.

use std::time::Duration;

use ctx_core::contract::ResolverAnswer;
use ctx_storage::front::{Admission, FrontEdge, Opened, OpenedCall};
use ctx_storage::posix::{Nonce, Sink};
use ctx_storage::stop::Stop;
use ctx_storage::sys::{dirname, is_file, logical, q, self_path};

/// The record layer's one refusal carrier: the exit code and the one stderr line every caller
/// prints. The operation refusals and the text views' refusals are this one type.
#[derive(Clone, Debug)]
pub struct Fail {
    /// The exit code the refusal carries.
    pub rc: i32,
    /// The one stderr line, byte for byte, that every caller prints.
    pub stderr: Vec<u8>,
}

impl Fail {
    /// The record layer's one refusal constructor: `<label>: error: <msg> (<code>)`.
    pub fn refuse(label: &[u8], rc: i32, code: &[u8], msg: &[u8]) -> Fail {
        Fail {
            rc,
            stderr: q(&[label, b": error: ", msg, b" (", code, b")\n"]),
        }
    }
}

/// The refusal line's body, `<message> (<code>)`, without its function prefix or newline.
/// [`Fail::stderr`] stays the byte path; Display is the lossy form for error reporting.
impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let line = self
            .stderr
            .strip_suffix(b"\n")
            .unwrap_or(self.stderr.as_slice());
        let body = line
            .windows(9)
            .position(|w| w == b": error: ")
            .map(|p| &line[p + 9..])
            .unwrap_or(line);
        f.write_str(&String::from_utf8_lossy(body))
    }
}

impl std::error::Error for Fail {}

/// The record layer's store handle: the namespace the caller answers for, the storage opened
/// for its workspace, the app's edge option values, the migration's freeze token, the help
/// override, the warning a call relays, and the per-store nonce sequence.
pub struct Store {
    pub ns: Vec<u8>,
    opened: Opened,
    edge: FrontEdge,
    /// The migration's freeze token, passed to this store's calls alone and never put in the
    /// process environment or handed to hooks and installers.
    freeze: Option<Vec<u8>>,
    help: Option<bool>,
    /// The warning the last store call relayed, extended when a read comes from the deprecated
    /// fallback root; a caller clears it before a read it judges.
    pub notice: std::cell::RefCell<Vec<u8>>,
    nonce: std::cell::Cell<Nonce>,
}

impl Store {
    /// The store of the caller's argv0 path over the opened storage and edge values.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the caller path names no module namespace.
    pub fn new(
        opened: &Opened,
        edge: &FrontEdge,
        argv0: &std::ffi::OsString,
    ) -> Result<Store, Fail> {
        let ns = namespace_of(&self_path(argv0))?;
        Ok(Store::open(opened, edge, &ns))
    }

    /// The store of a namespace the caller names over the opened storage and edge values: a
    /// builtin verb answering for its own module in process, the data program's argv0 path never
    /// needed.
    pub fn open(opened: &Opened, edge: &FrontEdge, ns: &[u8]) -> Store {
        Store {
            ns: ns.to_vec(),
            opened: opened.clone(),
            edge: edge.clone(),
            freeze: None,
            help: None,
            notice: std::cell::RefCell::new(Vec::new()),
            nonce: std::cell::Cell::new(Nonce::edge(edge.nonce_seed)),
        }
    }

    /// The workspace root the opened storage holds.
    pub fn root(&self) -> &[u8] {
        &self.opened.root
    }

    pub(crate) fn opened(&self) -> &Opened {
        &self.opened
    }

    pub(crate) fn edge(&self) -> &FrontEdge {
        &self.edge
    }

    pub(crate) fn next_nonce(&self) -> Nonce {
        let nonce = self.nonce.get();
        let mut next = nonce;
        let _ = next.tail();
        self.nonce.set(next);
        nonce
    }

    fn copy(&self) -> Store {
        Store {
            ns: self.ns.clone(),
            opened: self.opened.clone(),
            edge: self.edge.clone(),
            freeze: self.freeze.clone(),
            help: self.help,
            notice: std::cell::RefCell::new(Vec::new()),
            nonce: std::cell::Cell::new(self.nonce.get()),
        }
    }

    /// A copy of this store carrying the migration's freeze token as a value: its calls receive
    /// the token for this store's calls alone, the process environment untouched and every hook
    /// and installer started elsewhere seeing no token.
    pub fn with_freeze(&self, token: Option<Vec<u8>>) -> Store {
        let mut copy = self.copy();
        copy.freeze = token;
        copy
    }

    /// A copy of this store carrying a help mode override for its calls: the migrate planning
    /// reads under the dry or real mode as a call value without touching the process environment.
    pub fn with_help(&self, help: bool) -> Store {
        let mut copy = self.copy();
        copy.help = Some(help);
        copy
    }

    /// A copy of this store carrying a stop value for its calls: the stop rides this copy's edge
    /// for this store's calls alone, the process environment untouched and every other store
    /// keeping its own stop.
    pub fn with_stop(&self, stop: Stop) -> Store {
        let mut copy = self.copy();
        copy.edge.stop = stop;
        copy
    }

    /// The configured driver's read only probe of what the namespace's storage holds beyond
    /// its documents.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the driver refuses the probe.
    pub fn leftovers(&self) -> Result<Vec<u8>, Fail> {
        self.call(b"storage.leftovers", &[], b"")
    }

    /// The configured driver's health probe of its namespace.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the driver refuses the probe.
    pub fn health(&self) -> Result<Vec<u8>, Fail> {
        self.call(b"storage.health", &[], b"")
    }

    fn call(&self, method: &[u8], args: &[&[u8]], input: &[u8]) -> Result<Vec<u8>, Fail> {
        let mut argv: Vec<Vec<u8>> = Vec::with_capacity(args.len() + 2);
        argv.push(method.to_vec());
        argv.push(self.ns.clone());
        argv.extend(args.iter().map(|a| a.to_vec()));
        let mut reader: &[u8] = input;
        let answer = self.opened.call(
            &self.edge,
            OpenedCall {
                admission: Admission::Module,
                args: &argv,
                input: &mut reader,
                move_token: self.freeze.clone().unwrap_or_default(),
                help: self.help,
                env_driver: None,
                nonce: self.next_nonce(),
                arm: None,
                driver: None,
                out: Sink::capture(),
                err: Sink::capture(),
            },
        );
        if answer.rc != 0 {
            return Err(Fail {
                rc: answer.rc,
                stderr: answer.stderr,
            });
        }
        self.notice.borrow_mut().extend_from_slice(&answer.stderr);
        Ok(answer.stdout)
    }

    /// One key's raw value; None when the store does not hold it.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the read fails for any reason but absence.
    pub fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>, Fail> {
        match self.call(b"store.get", &[key], b"") {
            Ok(v) => Ok(Some(v)),
            Err(f) if f.rc == 1 => Ok(None),
            Err(f) => Err(f),
        }
    }

    /// Several keys' raw values in the asked order; None when the store does not hold one.
    ///
    /// The keys travel as one batched `store.get` call while their bytes stay within the
    /// argument budget [`GET_ARGV_BUDGET`], the portable bound that keeps the call's argv below
    /// the Windows command line limit; a larger ask is split into ordered chunks, each answered
    /// whole in place, so the values and any failure keep the asked order.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when a read fails or the get answer is malformed.
    pub fn get_many(&self, keys: &[&[u8]]) -> Result<Vec<Option<Vec<u8>>>, Fail> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let mut out: Vec<Option<Vec<u8>>> = Vec::with_capacity(keys.len());
        let mut start = 0;
        while start < keys.len() {
            let mut end = start;
            let mut used = 0usize;
            while end < keys.len() {
                let cost = keys[end].len().saturating_add(1);
                if end > start && used.saturating_add(cost) > GET_ARGV_BUDGET {
                    break;
                }
                used = used.saturating_add(cost);
                end += 1;
            }
            if end == start {
                end = start + 1;
            }
            let chunk = &keys[start..end];
            if chunk.len() == 1 {
                out.push(self.get(chunk[0])?);
            } else {
                let ans = self.call(b"store.get", chunk, b"")?;
                out.extend(decode_get_many(&ans, chunk)?);
            }
            start = end;
        }
        Ok(out)
    }

    /// Several keys' raw values on the shared logic's record path, in the asked order; `None`
    /// when the store does not hold one. The keys travel batched under [`GET_ARGV_BUDGET`], the
    /// same as [`Store::get_many`], and storage's reserved areas are admitted for every key.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when a read fails or the get answer is malformed.
    pub fn record_get_many(&self, keys: &[&[u8]]) -> Result<Vec<Option<Vec<u8>>>, Fail> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let mut out: Vec<Option<Vec<u8>>> = Vec::with_capacity(keys.len());
        let mut start = 0;
        while start < keys.len() {
            let mut end = start;
            let mut used = 0usize;
            while end < keys.len() {
                let cost = keys[end].len().saturating_add(1);
                if end > start && used.saturating_add(cost) > GET_ARGV_BUDGET {
                    break;
                }
                used = used.saturating_add(cost);
                end += 1;
            }
            if end == start {
                end = start + 1;
            }
            let chunk = &keys[start..end];
            if chunk.len() == 1 {
                out.push(self.record_get(chunk[0])?);
            } else {
                let ans = self.call(b"record.get", chunk, b"")?;
                out.extend(decode_get_many(&ans, chunk)?);
            }
            start = end;
        }
        Ok(out)
    }

    /// The keys under a prefix, read from the driver's answer.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the listing call fails; an answer the flattener refuses reads as
    /// no keys here, where [`Store::list_checked`] refuses it.
    pub fn list(&self, prefix: &[u8]) -> Result<Vec<Vec<u8>>, Fail> {
        let ans = self.call(b"store.list", &[prefix], b"")?;
        Ok(parse_keys(&ans))
    }

    /// The listing read whole: an answer the flattener refuses is malformed, never a short
    /// list.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the call fails or the answer is not a whole listing.
    pub fn list_checked(&self, prefix: &[u8]) -> Result<Vec<Vec<u8>>, Fail> {
        let ans = self.call(b"store.list", &[prefix], b"")?;
        if ctx_storage::json::flatten(&ans).is_err() {
            return Err(Fail {
                rc: 2,
                stderr:
                    b"store.list: error: cannot read the key listing whole (ERR_STORAGE_READ)\n"
                        .to_vec(),
            });
        }
        Ok(parse_keys(&ans))
    }

    /// The keys under a prefix on the shared logic's record path, where storage's reserved areas
    /// are admitted, read from the driver's answer.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the listing call fails; an answer the flattener refuses reads as
    /// no keys here, where [`Store::list_checked`] refuses it.
    pub fn record_list(&self, prefix: &[u8]) -> Result<Vec<Vec<u8>>, Fail> {
        let ans = self.call(b"record.list", &[prefix], b"")?;
        Ok(parse_keys(&ans))
    }

    /// One all or nothing batch, the driver's own input grammar.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the driver refuses the batch.
    pub fn batch(&self, input: &[u8]) -> Result<(), Fail> {
        self.call(b"store.batch", &[], input).map(|_| ())
    }

    /// One key's raw value on the shared logic's record path, where storage's reserved areas are
    /// admitted; `None` when the store does not hold it.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the read fails for any reason but absence.
    pub fn record_get(&self, key: &[u8]) -> Result<Option<Vec<u8>>, Fail> {
        match self.call(b"record.get", &[key], b"") {
            Ok(v) => Ok(Some(v)),
            Err(f) if f.rc == 1 => Ok(None),
            Err(f) => Err(f),
        }
    }

    /// One value written raw under its key on the shared logic's record path.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the driver refuses the write.
    pub fn record_put(&self, key: &[u8], value: &[u8]) -> Result<(), Fail> {
        self.call(b"record.put", &[key], value).map(|_| ())
    }

    /// One key deleted on the shared logic's record path.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the driver refuses the delete.
    pub fn record_delete(&self, key: &[u8]) -> Result<(), Fail> {
        self.call(b"record.delete", &[key], b"").map(|_| ())
    }

    /// One all or nothing batch on the shared logic's record path, where storage's reserved areas
    /// are admitted for the batch's keys.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the driver refuses the batch.
    pub fn record_batch(&self, input: &[u8]) -> Result<(), Fail> {
        self.call(b"record.batch", &[], input).map(|_| ())
    }

    /// One value written raw under its key.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the driver refuses the write.
    pub fn put(&self, key: &[u8], value: &[u8]) -> Result<(), Fail> {
        self.call(b"store.put", &[key], value).map(|_| ())
    }

    /// The conditional write as its own call: the op, the key, the fingerprint or `absent` word,
    /// and the value a put carries.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the driver refuses the condition.
    pub fn cond(&self, op: &[u8], key: &[u8], expect: &[u8], value: &[u8]) -> Result<(), Fail> {
        self.call(b"store.cond", &[op, key, expect], value)
            .map(|_| ())
    }

    /// A module's own data read, in the store contract's own words: the whole call, the driver's
    /// answer byte for byte.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the driver refuses the call.
    pub fn data(&self, call: &ctx_core::contract::DataCall) -> Result<Vec<u8>, Fail> {
        use ctx_core::contract::DataCall;
        match call {
            DataCall::Get { keys } => {
                let refs: Vec<&[u8]> = keys.iter().map(|k| k.as_bytes()).collect();
                self.call(b"store.get", &refs, b"")
            }
            DataCall::List { prefix } => self.call(b"store.list", &[prefix.as_bytes()], b""),
            DataCall::Scan => self.call(b"store.scan", &[], b""),
            DataCall::Search { mode, limit, query } => {
                self.search_with(mode, limit.as_deref().unwrap_or(b"0"), query)
            }
            DataCall::Place => self.call(b"storage.place", &[], b""),
        }
    }

    /// The exact search over the namespace, every matching row: the mode and limit in argv,
    /// the query on stdin in the payload escape.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the driver refuses the search.
    pub fn search(&self, query: &[u8]) -> Result<Vec<u8>, Fail> {
        self.search_with(b"exact", b"0", query)
    }

    /// The search over the namespace with the mode and limit the caller names, the query on
    /// stdin in the payload escape.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the driver refuses the search.
    pub fn search_with(&self, mode: &[u8], limit: &[u8], query: &[u8]) -> Result<Vec<u8>, Fail> {
        let input = q(&[b"query=", &ctx_storage::records::esc(query), b"\n"]);
        self.call(b"store.search", &[mode, limit], &input)
    }

    /// The driver's search mode registry, one name TAB description line per mode; the
    /// diagnose `modes` takes no namespace.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the `modes` call fails.
    pub fn modes(&self) -> Result<Vec<u8>, Fail> {
        let args = vec![b"modes".to_vec()];
        let mut reader: &[u8] = b"";
        let answer = self.opened.call(
            &self.edge,
            OpenedCall {
                admission: Admission::Module,
                args: &args,
                input: &mut reader,
                move_token: Vec::new(),
                help: self.help,
                env_driver: None,
                nonce: self.next_nonce(),
                arm: None,
                driver: None,
                out: Sink::capture(),
                err: Sink::capture(),
            },
        );
        if answer.rc == 0 {
            Ok(answer.stdout)
        } else {
            Err(Fail {
                rc: answer.rc,
                stderr: answer.stderr,
            })
        }
    }

    /// The library lock of the namespace: the folder its holder's pid names while a read and
    /// its write belong together, in its own family, released on drop. The holder is the one
    /// handed in, as the turn takes it, never a process id read here.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the lock folder cannot be made, its holder pid cannot be written,
    /// or the lock stays held past the wait handed in.
    pub fn lock(&self, who: u32, wait: Duration) -> Result<LibLock, Fail> {
        LibLock::take_waiting(self.root(), &self.ns, who, wait)
    }

    /// One configuration hook call in process: the store's opened workspace with no
    /// `CTX_STORAGE_DRIVER` value, no freeze token, and the edge's help mode, its driver
    /// stderr kept for the configuration hook's relay.
    fn hook_call(&self, args: Vec<Vec<u8>>) -> ResolverAnswer {
        let mut reader: &[u8] = b"";
        let answer = self.opened.call(
            &self.edge,
            OpenedCall {
                admission: Admission::Module,
                args: &args,
                input: &mut reader,
                move_token: Vec::new(),
                help: None,
                env_driver: Some(Vec::new()),
                nonce: self.next_nonce(),
                arm: None,
                driver: None,
                out: Sink::capture(),
                err: Sink::capture(),
            },
        );
        ResolverAnswer {
            code: answer.rc,
            out: answer.stdout,
            err: answer.stderr,
        }
    }

    /// Whether the configured driver resolves at all, as a value call.
    pub fn resolve_driver(&self, driver: &[u8]) -> ResolverAnswer {
        self.hook_call(vec![b"resolve".to_vec(), driver.to_vec()])
    }

    /// The storage move's state as a value call.
    pub fn move_state(&self) -> ResolverAnswer {
        self.hook_call(vec![b"move-state".to_vec()])
    }

    /// The storage core's declaration listing: the hook's `store-data --list`.
    pub fn declaration_list(&self) -> ResolverAnswer {
        let answer = ctx_storage::store_data::answer(Some(self.root()), b"", &[b"--list"]);
        ResolverAnswer {
            code: answer.rc,
            out: answer.stdout,
            err: Vec::new(),
        }
    }

    /// One namespace's keys through one driver as a value call:
    /// `--driver=<driver> store.list <namespace>`.
    pub fn driver_keys(&self, driver: &[u8], namespace: &[u8]) -> ResolverAnswer {
        let opt = q(&[b"--driver=", driver]);
        self.hook_call(vec![opt, b"store.list".to_vec(), namespace.to_vec()])
    }

    /// Whether the driver declares a capability.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the capability probe fails other than by absence.
    pub fn has(&self, cap: &[u8]) -> Result<bool, Fail> {
        let args = vec![b"has".to_vec(), cap.to_vec()];
        let mut reader: &[u8] = b"";
        let answer = self.opened.call(
            &self.edge,
            OpenedCall {
                admission: Admission::Module,
                args: &args,
                input: &mut reader,
                move_token: Vec::new(),
                help: self.help,
                env_driver: None,
                nonce: self.next_nonce(),
                arm: None,
                driver: None,
                out: Sink::capture(),
                err: Sink::capture(),
            },
        );
        if answer.rc == 0 {
            Ok(true)
        } else if answer.rc == 1 {
            Ok(false)
        } else {
            Err(Fail {
                rc: 2,
                stderr: answer.stderr,
            })
        }
    }

    /// The driver's promotion of a retired prefix.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the driver refuses the promotion.
    pub fn promote(&self, prefix: &[u8]) -> Result<Vec<u8>, Fail> {
        self.call(b"store.promote", &[prefix], b"")
    }

    /// The storage core's leftovers sweep.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the sweep refuses.
    pub fn sweep(&self, args: &[&[u8]]) -> Result<Vec<u8>, Fail> {
        self.call(b"storage.sweep", args, b"")
    }

    /// The storage core's data reader as a value function: its answer, or the refusal line the
    /// reader answered.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the reader's call fails.
    pub fn data_reader(&self, ns: &[u8], flag: &[u8]) -> Result<Vec<u8>, Fail> {
        let answer = ctx_storage::store_data::answer(Some(self.root()), b"", &[ns, flag]);
        if answer.rc != 0 {
            return Err(Fail {
                rc: answer.rc,
                stderr: answer.stderr,
            });
        }
        Ok(answer.stdout)
    }
}

/// The library lock a write holds from its read to its commit: the turn's namespace filling,
/// removed on drop, a signal included by the run's cleanup list.
pub use crate::turn::LibLock;

/// The keys of a store.list answer, one per line, as u_keys_parse read them.
pub fn parse_keys(ans: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for line in ans.split(|&c| c == b'\n') {
        let Some(p) = line.windows(8).position(|w| w == b"\"keys\":[") else {
            continue;
        };
        let mut s = &line[p + 8..];
        if let Some(e) = s.iter().position(|&c| c == b']') {
            s = &s[..e];
        }
        let s = s.strip_prefix(b"\"").unwrap_or(s);
        let s = s.strip_suffix(b"\"").unwrap_or(s);
        if s.is_empty() {
            continue;
        }
        let mut from = 0;
        loop {
            match find_from(s, b"\",\"", from) {
                Some(i) => {
                    out.push(s[from..i].to_vec());
                    from = i + 3;
                }
                None => {
                    out.push(s[from..].to_vec());
                    break;
                }
            }
        }
    }
    out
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

/// The batched get's argument budget in bytes: the keys and one separator byte each stay under
/// this, leaving room for the call's own words below the Windows command
/// line limit of 32,767 UTF-16 units (UTF-8 bytes bound the UTF-16 units of every key).
pub const GET_ARGV_BUDGET: usize = 16 * 1024;

/// One decoded item of a batched get answer: its key and its value, None when marked missing.
type GetItem = (Vec<u8>, Option<Vec<u8>>);

/// One batched get answer's items, checked against the keys asked in order: each item's decoded
/// key must equal the asked key at its position, and a missing marker or a value (plain or
/// base64) answers the key's value. Any other shape is malformed.
fn decode_get_many(ans: &[u8], keys: &[&[u8]]) -> Result<Vec<Option<Vec<u8>>>, Fail> {
    let malformed = || Fail {
        rc: 2,
        stderr: b"store.get: error: the get answer is malformed (ERR_STORAGE_READ)\n".to_vec(),
    };
    let items = parse_get_items(ans).ok_or_else(malformed)?;
    if items.len() != keys.len() {
        return Err(malformed());
    }
    let mut out: Vec<Option<Vec<u8>>> = Vec::with_capacity(items.len());
    for ((key, value), asked) in items.into_iter().zip(keys.iter()) {
        if key.as_slice() != *asked {
            return Err(malformed());
        }
        out.push(value);
    }
    Ok(out)
}

/// The batched get answer's `{namespace, items}` object as (key, value) pairs in item order:
/// `value` is the packed JSON string, `value_b64` the base64 of a value holding NUL, and
/// `missing: true` an absent key.
fn parse_get_items(ans: &[u8]) -> Option<Vec<GetItem>> {
    let mut p = Json { s: ans, i: 0 };
    p.take(b'{')?;
    let mut items: Option<Vec<GetItem>> = None;
    p.ws();
    if p.peek() == Some(b'}') {
        p.i += 1;
    } else {
        loop {
            let field = p.string()?;
            p.take(b':')?;
            if field == b"items" {
                items = Some(p.items_array()?);
            } else if field == b"namespace" {
                p.string()?;
            } else {
                p.skip_value(0)?;
            }
            p.ws();
            match p.peek() {
                Some(b',') => p.i += 1,
                Some(b'}') => {
                    p.i += 1;
                    break;
                }
                _ => return None,
            }
        }
    }
    p.ws();
    if p.i != p.s.len() {
        return None;
    }
    items
}

/// A bounded JSON reader for the batched get answer's own shape.
struct Json<'a> {
    s: &'a [u8],
    i: usize,
}

impl Json<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }

    fn ws(&mut self) {
        while self
            .peek()
            .is_some_and(|c| matches!(c, b' ' | b'\t' | b'\r' | b'\n'))
        {
            self.i += 1;
        }
    }

    fn take(&mut self, b: u8) -> Option<()> {
        self.ws();
        if self.peek() == Some(b) {
            self.i += 1;
            Some(())
        } else {
            None
        }
    }

    fn word(&mut self, lit: &[u8]) -> Option<()> {
        self.ws();
        if self.s.get(self.i..self.i.checked_add(lit.len())?) == Some(lit) {
            self.i += lit.len();
            Some(())
        } else {
            None
        }
    }

    fn string(&mut self) -> Option<Vec<u8>> {
        self.take(b'"')?;
        let mut o = Vec::new();
        loop {
            let c = self.peek()?;
            self.i += 1;
            match c {
                b'"' => return Some(o),
                b'\\' => {
                    let e = self.peek()?;
                    self.i += 1;
                    match e {
                        b'"' => o.push(b'"'),
                        b'\\' => o.push(b'\\'),
                        b'/' => o.push(b'/'),
                        b'b' => o.push(8),
                        b'f' => o.push(12),
                        b'n' => o.push(b'\n'),
                        b'r' => o.push(b'\r'),
                        b't' => o.push(b'\t'),
                        b'u' => {
                            let v = hex4(self.s, self.i)?;
                            self.i += 4;
                            let cp = if (0xD800..=0xDBFF).contains(&v) {
                                if self.s.get(self.i) != Some(&b'\\')
                                    || self.s.get(self.i + 1) != Some(&b'u')
                                {
                                    return None;
                                }
                                let low = hex4(self.s, self.i + 2)?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return None;
                                }
                                self.i += 6;
                                0x1_0000 + ((v - 0xD800) << 10) + (low - 0xDC00)
                            } else if (0xDC00..=0xDFFF).contains(&v) {
                                return None;
                            } else {
                                v
                            };
                            let ch = char::from_u32(cp)?;
                            let mut buf = [0u8; 4];
                            o.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        }
                        _ => return None,
                    }
                }
                _ => o.push(c),
            }
        }
    }

    fn items_array(&mut self) -> Option<Vec<GetItem>> {
        self.take(b'[')?;
        let mut items = Vec::new();
        self.ws();
        if self.peek() == Some(b']') {
            self.i += 1;
            return Some(items);
        }
        loop {
            self.take(b'{')?;
            let mut key: Option<Vec<u8>> = None;
            let mut value: Option<Option<Vec<u8>>> = None;
            let mut missing = false;
            loop {
                let field = self.string()?;
                self.take(b':')?;
                match field.as_slice() {
                    b"key" => key = Some(self.string()?),
                    b"value" if value.is_none() => value = Some(Some(self.string()?)),
                    b"value_b64" if value.is_none() => {
                        let text = self.string()?;
                        value = Some(Some(b64_decode(&text)?));
                    }
                    b"missing" if value.is_none() => {
                        if self.word(b"true").is_some() {
                            missing = true;
                        } else if self.word(b"false").is_some() {
                            missing = false;
                        } else {
                            return None;
                        }
                    }
                    _ => return None,
                }
                self.ws();
                match self.peek() {
                    Some(b',') => self.i += 1,
                    Some(b'}') => {
                        self.i += 1;
                        break;
                    }
                    _ => return None,
                }
            }
            let key = key?;
            let item_value = if missing {
                if value.is_some() {
                    return None;
                }
                None
            } else {
                Some(value??)
            };
            items.push((key, item_value));
            self.ws();
            match self.peek() {
                Some(b',') => {
                    self.i += 1;
                    self.ws();
                    if self.peek() == Some(b']') {
                        return None;
                    }
                }
                Some(b']') => {
                    self.i += 1;
                    break;
                }
                _ => return None,
            }
        }
        Some(items)
    }

    fn skip_value(&mut self, depth: usize) -> Option<()> {
        if depth > 32 {
            return None;
        }
        self.ws();
        match self.peek()? {
            b'"' => {
                self.string()?;
                Some(())
            }
            b'{' => {
                self.i += 1;
                self.ws();
                if self.peek() == Some(b'}') {
                    self.i += 1;
                    return Some(());
                }
                loop {
                    self.string()?;
                    self.take(b':')?;
                    self.skip_value(depth + 1)?;
                    self.ws();
                    match self.peek() {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            break;
                        }
                        _ => return None,
                    }
                }
                Some(())
            }
            b'[' => {
                self.i += 1;
                self.ws();
                if self.peek() == Some(b']') {
                    self.i += 1;
                    return Some(());
                }
                loop {
                    self.skip_value(depth + 1)?;
                    self.ws();
                    match self.peek() {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            break;
                        }
                        _ => return None,
                    }
                }
                Some(())
            }
            _ => {
                let start = self.i;
                while let Some(c) = self.peek() {
                    if matches!(c, b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n') {
                        break;
                    }
                    self.i += 1;
                }
                (self.i > start).then_some(())
            }
        }
    }
}

fn hex4(s: &[u8], at: usize) -> Option<u32> {
    let mut v = 0u32;
    for j in 0..4 {
        let c = *s.get(at + j)?;
        let d = match c {
            b'0'..=b'9' => u32::from(c - b'0'),
            b'a'..=b'f' => u32::from(c - b'a') + 10,
            b'A'..=b'F' => u32::from(c - b'A') + 10,
            _ => return None,
        };
        v = (v << 4) | d;
    }
    Some(v)
}

/// Standard padded base64, refusing a malformed answer's body.
fn b64_decode(s: &[u8]) -> Option<Vec<u8>> {
    const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    if !s.len().is_multiple_of(4) {
        return None;
    }
    let val = |c: u8| B64.iter().position(|&b| b == c).map(|i| i as u32);
    let mut o = Vec::with_capacity(s.len() / 4 * 3);
    let groups = s.len() / 4;
    for (g, c) in s.chunks(4).enumerate() {
        let last = g + 1 == groups;
        let pad = c.iter().rev().take_while(|&&b| b == b'=').count();
        if pad > 2 || (pad > 0 && !last) {
            return None;
        }
        let mut n = 0u32;
        for &b in &c[..4 - pad] {
            n = (n << 6) | val(b)?;
        }
        n <<= 6 * pad as u32;
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        if (pad == 2 && (n & 0xffff) != 0) || (pad == 1 && (n & 0xff) != 0) {
            return None;
        }
        o.extend_from_slice(&bytes[..3 - pad]);
    }
    Some(o)
}

/// store_lib_ns: the caller's namespace, its script's path folded and walked to the nearest
/// folder holding a module manifest.
fn namespace_of(me: &[u8]) -> Result<Vec<u8>, Fail> {
    if ctx_storage::sys::root_len(me) == 0 {
        return Err(Fail {
            rc: 1,
            stderr: b"unit: error: the calling script runs by a relative path, so its module cannot be found (run it by its absolute path, as ctx dispatch does) (ERR_INVALID_ARGUMENT)\n".to_vec(),
        });
    }
    let p = logical(me);
    let mut d = dirname(&p);
    loop {
        if is_file(&q(&[&d, b"/module"])) {
            let name = d.rsplit(|&c| c == b'/').next().unwrap_or(&d).to_vec();
            return Ok(name);
        }
        if d.is_empty() || ctx_storage::sys::is_root(&d) {
            break;
        }
        d = dirname(&d);
    }
    Err(Fail {
        rc: 1,
        stderr: b"unit: error: the calling script sits in no module folder (no folder above it holds a module manifest), so it has no namespace (ERR_INVALID_ARGUMENT)\n".to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::decode_get_many;

    const MALFORMED: &[u8] = b"store.get: error: the get answer is malformed (ERR_STORAGE_READ)\n";

    fn asked() -> [&'static [u8]; 2] {
        [b"u/a", b"u/b"]
    }

    #[test]
    fn decode_get_many_refuses_every_malformed_answer_shape() {
        for body in [
            "{\"namespace\":\"unit\",\"items\":[{\"key\":\"u/a\",\"value\":\"a\"}]}",
            "{\"namespace\":\"unit\",\"items\":[{\"key\":\"u/wrong\",\"value\":\"a\"},{\"key\":\"u/b\",\"missing\":true}]}",
            "{\"namespace\":\"unit\",\"items\":[{\"key\":\"u/a\",\"value_b64\":\"!!!\"},{\"key\":\"u/b\",\"missing\":true}]}",
            "{\"namespace\":\"unit\",\"items\":[{\"key\":\"u/a\",\"missing\":true,\"value\":\"x\"},{\"key\":\"u/b\",\"missing\":true}]}",
            "{\"namespace\":\"unit\",\"items\":[{\"key\":\"u/a\",\"value\":\"unterminated",
        ] {
            let fail = decode_get_many(body.as_bytes(), &asked())
                .expect_err("the malformed answer is refused");
            assert_eq!(fail.rc, 2, "{body}");
            assert_eq!(fail.stderr, MALFORMED, "{body}");
        }
        let ans = b"{\"namespace\":\"unit\",\"items\":[{\"key\":\"u/a\",\"missing\":true},{\"key\":\"u/b\",\"value\":\"\\u00e7\\ud83d\\ude00\"}]}".as_slice();
        assert_eq!(
            decode_get_many(ans, &asked()).expect("the decoded answer"),
            vec![None, Some("\u{e7}\u{1f600}".as_bytes().to_vec())]
        );
        let ans = b"{\"namespace\":\"unit\",\"items\":[{\"key\":\"u/a\",\"value_b64\":\"YQBi/w==\"},{\"key\":\"u/b\",\"value\":\"hello\\nworld\\t\\\"q\\\"\\\\slash\"}]}".as_slice();
        assert_eq!(
            decode_get_many(ans, &asked()).expect("the decoded answer"),
            vec![
                Some(b"a\0b\xff".to_vec()),
                Some(b"hello\nworld\t\"q\"\\slash".to_vec())
            ]
        );
    }
}
