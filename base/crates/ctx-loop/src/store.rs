//! The loop's storage layer: the namespace and workspace the caller names and the configured
//! driver reached through the storage core's resolver exactly as the module library reached it.
//! It moved here from the record crate; the old path re-uses it, and every storage gate stays in
//! the resolver.

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;

use ctx_core::contract::ResolverAnswer;
use ctx_storage::sys::{
    dirname, env_bytes, is_file, logical, os_bytes, path_of, placed, q, searchable, self_path,
    shell_pwd, status_rc,
};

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

/// The storage child a call is waiting for, registered for the app's signal cleanup until the
/// call returns.
struct Flight(i32);

impl Flight {
    fn new(child: &std::process::Child) -> Flight {
        let pid = child.id() as i32;
        crate::clean::child(pid);
        Flight(pid)
    }
}

impl Drop for Flight {
    fn drop(&mut self) {
        crate::clean::release_child(self.0);
    }
}

/// The record layer's store handle: the namespace the caller answers for, its workspace root,
/// the drawer's resolver when one is installed, and the warning a call relays after its answer.
pub struct Store {
    pub ns: Vec<u8>,
    pub root: Vec<u8>,
    resolver: Option<Vec<u8>>,
    /// The migration's freeze token, passed to the resolver child alone for this store's calls
    /// and never put in the process environment or handed to hooks and installers.
    freeze: Option<Vec<u8>>,
    /// The warning the last store call relayed, extended when a read comes from the deprecated
    /// fallback root; a caller clears it before a read it judges.
    pub notice: std::cell::RefCell<Vec<u8>>,
}

fn resolver(root: &[u8]) -> Option<Vec<u8>> {
    let env = env_bytes("CTX_STORE_RESOLVER");
    if !env.is_empty() {
        return Some(env);
    }
    [
        placed(&q(&[root, b"/.contexture/storage/scripts/driver-resolver"])),
        placed(&q(&[
            root,
            b"/base/.contexture/storage/scripts/driver-resolver",
        ])),
    ]
    .into_iter()
    .find(|p| searchable(p))
}

impl Store {
    /// The store of the caller's argv0 path: its unit namespace and workspace root.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the caller path names no module namespace.
    pub fn new(argv0: &std::ffi::OsString) -> Result<Store, Fail> {
        let root = store_root();
        let ns = namespace_of(&self_path(argv0))?;
        let r = resolver(&root);
        if r.is_none() {
            return Ok(Store {
                ns,
                root,
                resolver: None,
                freeze: None,
                notice: std::cell::RefCell::new(Vec::new()),
            });
        }
        Ok(Store {
            ns,
            root,
            resolver: r,
            freeze: None,
            notice: std::cell::RefCell::new(Vec::new()),
        })
    }

    /// The store of a namespace the caller names: a builtin verb answering for its own module
    /// in process, the data program's argv0 path never needed.
    pub fn open(root: &[u8], ns: &[u8]) -> Store {
        Store {
            ns: ns.to_vec(),
            root: root.to_vec(),
            resolver: resolver(root),
            freeze: None,
            notice: std::cell::RefCell::new(Vec::new()),
        }
    }

    /// A copy of this store carrying the migration's freeze token as a value: its resolver
    /// child receives `CTX_STORAGE_MOVE` for this store's calls alone, the process environment
    /// untouched and every hook and installer started elsewhere seeing no token.
    pub fn with_freeze(&self, token: Option<Vec<u8>>) -> Store {
        Store {
            ns: self.ns.clone(),
            root: self.root.clone(),
            resolver: self.resolver.clone(),
            freeze: token,
            notice: std::cell::RefCell::new(Vec::new()),
        }
    }

    /// The configured driver's read only probe of what the namespace's storage holds beyond
    /// its documents.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the resolver is absent or the driver refuses the probe.
    pub fn leftovers(&self) -> Result<Vec<u8>, Fail> {
        self.call(b"storage.leftovers", &[], b"")
    }

    /// The configured driver's health probe of its namespace.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the resolver is absent or the driver refuses the probe.
    pub fn health(&self) -> Result<Vec<u8>, Fail> {
        self.call(b"storage.health", &[], b"")
    }

    fn call(&self, method: &[u8], args: &[&[u8]], input: &[u8]) -> Result<Vec<u8>, Fail> {
        let Some(r) = &self.resolver else {
            return Err(Fail {
                rc: 2,
                stderr: q(&[
                    method,
                    b": error: the storage core resolver is not installed (ERR_DRIVER_NOT_FOUND)\n",
                ]),
            });
        };
        let mut c = Command::new(path_of(r));
        c.arg(path_of(method)).arg(path_of(&self.ns));
        for a in args {
            c.arg(path_of(a));
        }
        c.current_dir(path_of(&self.root))
            .env("CTX_ROOT", path_of(&self.root))
            .env_remove("CTX_DIR");
        match &self.freeze {
            Some(t) => {
                c.env("CTX_STORAGE_MOVE", path_of(t));
            }
            None => {
                c.env_remove("CTX_STORAGE_MOVE");
            }
        }
        c.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        ctx_storage::entry::child(&mut c);
        let mut child = match c.spawn() {
            Ok(c) => c,
            Err(e) => {
                return Err(Fail {
                    rc: spawn_rc(&e),
                    stderr: q(&[method, b": error: ", e.to_string().as_bytes(), b"\n"]),
                });
            }
        };
        let flight = Flight::new(&child);
        if let Some(mut si) = child.stdin.take() {
            let _sigpipe = ctx_storage::sys::ignore_sigpipe_guarded();
            let _ = si.write_all(input);
        }
        let out = match child.wait_with_output() {
            Ok(o) => o,
            Err(e) => {
                return Err(Fail {
                    rc: 1,
                    stderr: q(&[method, b": error: ", e.to_string().as_bytes(), b"\n"]),
                })
            }
        };
        drop(flight);
        let rc = status_rc(out.status);
        if rc != 0 {
            return Err(Fail {
                rc,
                stderr: out.stderr,
            });
        }
        self.notice.borrow_mut().extend_from_slice(&out.stderr);
        Ok(out.stdout)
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
    /// Returns [`Fail`] when the resolver is absent or the driver refuses the batch.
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
    /// Returns [`Fail`] when the resolver is absent or the driver refuses the write.
    pub fn record_put(&self, key: &[u8], value: &[u8]) -> Result<(), Fail> {
        self.call(b"record.put", &[key], value).map(|_| ())
    }

    /// One key deleted on the shared logic's record path.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the resolver is absent or the driver refuses the delete.
    pub fn record_delete(&self, key: &[u8]) -> Result<(), Fail> {
        self.call(b"record.delete", &[key], b"").map(|_| ())
    }

    /// One all or nothing batch on the shared logic's record path, where storage's reserved areas
    /// are admitted for the batch's keys.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the resolver is absent or the driver refuses the batch.
    pub fn record_batch(&self, input: &[u8]) -> Result<(), Fail> {
        self.call(b"record.batch", &[], input).map(|_| ())
    }

    /// One value written raw under its key.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the resolver is absent or the driver refuses the write.
    pub fn put(&self, key: &[u8], value: &[u8]) -> Result<(), Fail> {
        self.call(b"store.put", &[key], value).map(|_| ())
    }

    /// The conditional write as its own call: the op, the key, the fingerprint or `absent` word,
    /// and the value a put carries.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the resolver is absent or the driver refuses the condition.
    pub fn cond(&self, op: &[u8], key: &[u8], expect: &[u8], value: &[u8]) -> Result<(), Fail> {
        self.call(b"store.cond", &[op, key, expect], value)
            .map(|_| ())
    }

    /// A module's own data read, in the store contract's own words: the whole call, the driver's
    /// answer byte for byte.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the resolver is absent or the driver refuses the call.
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
    /// Returns [`Fail`] when the resolver is absent or the driver refuses the search.
    pub fn search(&self, query: &[u8]) -> Result<Vec<u8>, Fail> {
        self.search_with(b"exact", b"0", query)
    }

    /// The search over the namespace with the mode and limit the caller names, the query on
    /// stdin in the payload escape.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the resolver is absent or the driver refuses the search.
    pub fn search_with(&self, mode: &[u8], limit: &[u8], query: &[u8]) -> Result<Vec<u8>, Fail> {
        let input = q(&[b"query=", &ctx_storage::records::esc(query), b"\n"]);
        self.call(b"store.search", &[mode, limit], &input)
    }

    /// The driver's search mode registry, one name TAB description line per mode; the
    /// resolver's `modes` takes no namespace.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the resolver is absent or its `modes` call fails.
    pub fn modes(&self) -> Result<Vec<u8>, Fail> {
        let Some(r) = &self.resolver else {
            return Err(Fail { rc: 2, stderr: b"store.modes: error: the storage core resolver is not installed (ERR_DRIVER_NOT_FOUND)\n".to_vec() });
        };
        let mut c = Command::new(path_of(r));
        c.arg("modes")
            .current_dir(path_of(&self.root))
            .env("CTX_ROOT", path_of(&self.root))
            .env_remove("CTX_DIR");
        c.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        ctx_storage::entry::child(&mut c);
        match c.output() {
            Ok(o) if o.status.success() => Ok(o.stdout),
            Ok(o) => Err(Fail {
                rc: o.status.code().unwrap_or(2),
                stderr: o.stderr,
            }),
            Err(e) => Err(Fail {
                rc: spawn_rc(&e),
                stderr: q(&[b"store.modes: error: ", e.to_string().as_bytes(), b"\n"]),
            }),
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
        LibLock::take_waiting(&self.root, &self.ns, who, wait)
    }

    /// The resolver the configuration hook asks: the given one when it is executable, else the
    /// drawer's placed resolver, else the base mirror's, exactly today's hook's lookup.
    fn hook_resolver(&self) -> Option<Vec<u8>> {
        let given = env_bytes("CTX_STORE_RESOLVER");
        if !given.is_empty() && searchable(&given) && is_file(&given) {
            return Some(given);
        }
        [
            placed(&q(&[
                &self.root,
                b"/.contexture/storage/scripts/driver-resolver",
            ])),
            placed(&q(&[
                &self.root,
                b"/base/.contexture/storage/scripts/driver-resolver",
            ])),
        ]
        .into_iter()
        .find(|c| is_file(c) && searchable(c))
    }

    /// One configuration hook call: the tool beside the resolver, run from the workspace root
    /// with no CTX_STORAGE_ variable and no CTX_DIR, its CTX_ROOT and CTX_STORE_WORKSPACE the
    /// root, its stdin inherited or null as today's hook started it, its stderr dropped.
    fn hook_call(&self, tool: &[u8], args: &[&[u8]], inherit_stdin: bool) -> ResolverAnswer {
        let Some(rsv) = self.hook_resolver() else {
            return ResolverAnswer {
                code: 2,
                out: Vec::new(),
                err: Vec::new(),
            };
        };
        let prog = placed(&q(&[&dirname(&rsv), b"/", tool]));
        let mut c = Command::new(path_of(&prog));
        for a in args {
            c.arg(path_of(a));
        }
        for (k, _) in std::env::vars_os() {
            let k = os_bytes(&k);
            if k.strip_prefix(b"CTX_STORAGE_")
                .is_some_and(|r| r.iter().all(|&b| b.is_ascii_alphanumeric() || b == b'_'))
            {
                c.env_remove(path_of(&k));
            }
        }
        c.env_remove("CTX_DIR")
            .env("CTX_ROOT", path_of(&self.root))
            .env("CTX_STORE_WORKSPACE", path_of(&self.root))
            .current_dir(path_of(&self.root));
        c.stdin(if inherit_stdin {
            Stdio::inherit()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
        ctx_storage::entry::child(&mut c);
        match c.output() {
            Ok(o) => ResolverAnswer {
                code: o.status.code().unwrap_or(2),
                out: o.stdout,
                err: Vec::new(),
            },
            Err(e) => ResolverAnswer {
                code: spawn_rc(&e),
                out: Vec::new(),
                err: Vec::new(),
            },
        }
    }

    /// Whether the configured driver resolves at all: today's hook's `driver-resolver resolve`.
    pub fn resolve_driver(&self, driver: &[u8]) -> ResolverAnswer {
        self.hook_call(b"driver-resolver", &[b"resolve", driver], true)
    }

    /// The storage move's state: today's hook's `driver-resolver move-state`.
    pub fn move_state(&self) -> ResolverAnswer {
        self.hook_call(b"driver-resolver", &[b"move-state"], true)
    }

    /// The storage core's declaration listing: today's hook's `store-data --list`.
    pub fn declaration_list(&self) -> ResolverAnswer {
        self.hook_call(b"store-data", &[b"--list"], true)
    }

    /// One namespace's keys through one driver: today's hook's
    /// `driver-resolver --driver=<driver> store.list <namespace>`.
    pub fn driver_keys(&self, driver: &[u8], namespace: &[u8]) -> ResolverAnswer {
        let opt = q(&[b"--driver=", driver]);
        self.hook_call(b"driver-resolver", &[&opt, b"store.list", namespace], false)
    }

    /// Whether the driver declares a capability.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the resolver is absent or the capability probe fails.
    pub fn has(&self, cap: &[u8]) -> Result<bool, Fail> {
        let Some(r) = &self.resolver else {
            return Err(Fail { rc: 2, stderr: b"store.has: error: the storage core resolver is not installed (ERR_DRIVER_NOT_FOUND)\n".to_vec() });
        };
        let mut c = Command::new(path_of(r));
        c.arg("has")
            .arg(path_of(cap))
            .current_dir(path_of(&self.root))
            .env("CTX_ROOT", path_of(&self.root))
            .env_remove("CTX_DIR");
        c.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        ctx_storage::entry::child(&mut c);
        match c.output() {
            Ok(o) => {
                if o.status.success() {
                    Ok(true)
                } else if o.status.code() == Some(1) {
                    Ok(false)
                } else {
                    Err(Fail {
                        rc: 2,
                        stderr: o.stderr,
                    })
                }
            }
            Err(e) => Err(Fail {
                rc: spawn_rc(&e),
                stderr: q(&[b"store.has: error: ", e.to_string().as_bytes(), b"\n"]),
            }),
        }
    }

    /// The driver's promotion of a retired prefix.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the resolver is absent or the driver refuses the promotion.
    pub fn promote(&self, prefix: &[u8]) -> Result<Vec<u8>, Fail> {
        self.call(b"store.promote", &[prefix], b"")
    }

    /// The storage core's leftovers sweep.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the resolver is absent or the sweep refuses.
    pub fn sweep(&self, args: &[&[u8]]) -> Result<Vec<u8>, Fail> {
        self.call(b"storage.sweep", args, b"")
    }

    /// The storage core's data reader, found beside the resolver, under the drawer, or in the
    /// mirror: its answer, or the refusal line it printed.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when no data reader is installed or its call fails.
    pub fn data_reader(&self, ns: &[u8], flag: &[u8]) -> Result<Vec<u8>, Fail> {
        let mut paths: Vec<Vec<u8>> = Vec::new();
        if let Some(r) = &self.resolver {
            paths.push(placed(&q(&[&dirname(r.as_slice()), b"/store-data"])));
        }
        paths.push(placed(&q(&[
            &self.root,
            b"/.contexture/storage/scripts/store-data",
        ])));
        paths.push(placed(&q(&[
            &self.root,
            b"/base/.contexture/storage/scripts/store-data",
        ])));
        let Some(p) = paths.into_iter().find(|p| searchable(p)) else {
            return Err(Fail { rc: 2, stderr: b"store-data: error: the storage core data reader is not installed (ERR_DRIVER_NOT_FOUND)\n".to_vec() });
        };
        let mut c = Command::new(path_of(&p));
        c.arg(path_of(ns)).arg(path_of(flag));
        c.current_dir(path_of(&self.root))
            .env("CTX_STORE_WORKSPACE", path_of(&self.root))
            .env("CTX_ROOT", path_of(&self.root))
            .env_remove("CTX_DIR");
        c.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        ctx_storage::entry::child(&mut c);
        let child = c.spawn().map_err(|e| Fail {
            rc: spawn_rc(&e),
            stderr: q(&[b"store-data: error: ", e.to_string().as_bytes(), b"\n"]),
        })?;
        let flight = Flight::new(&child);
        let out = child.wait_with_output().map_err(|e| Fail {
            rc: spawn_rc(&e),
            stderr: q(&[b"store-data: error: ", e.to_string().as_bytes(), b"\n"]),
        })?;
        drop(flight);
        if !out.status.success() {
            return Err(Fail {
                rc: out.status.code().unwrap_or(2),
                stderr: out.stderr,
            });
        }
        Ok(out.stdout)
    }
}

/// The library lock a write holds from its read to its commit; removed on drop, a signal
/// included by the run's cleanup list.
/// The library lock a write holds from its read to its commit: the turn's namespace filling,
/// removed on drop, a signal included by the run's cleanup list.
pub use crate::turn::LibLock;

pub fn store_root() -> Vec<u8> {
    let r = env_bytes("CTX_STORE_ROOT");
    if !r.is_empty() {
        return r;
    }
    match ctx_storage::drawer::find(&shell_pwd()) {
        Ok(dir) => ctx_storage::drawer::workspace_root(&dir),
        Err(_) => ctx_storage::drawer::locate(&shell_pwd())
            .map(|dir| ctx_storage::drawer::workspace_root(&dir))
            .unwrap_or_else(shell_pwd),
    }
}

fn spawn_rc(e: &std::io::Error) -> i32 {
    if e.kind() == std::io::ErrorKind::NotFound {
        127
    } else {
        126
    }
}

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
/// this, leaving room for the resolver path and the call's own words below the Windows command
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
