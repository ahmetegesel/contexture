//! The record's storage layer: the namespace and workspace the caller names, the configured
//! driver reached through the storage core's resolver exactly as the module library reached it,
//! the unit lock, and the run's scratch folder. Every storage gate stays in the resolver.

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::{Mutex, Once};

use ctx_storage::sys::{
    alive_since, dirname, env_bytes, is_dir, is_file, logical, mkdir_p, path_of, placed, q,
    searchable, self_path, shell_pwd, status_rc,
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

/// The record layer's store handle: the namespace the caller answers for, its workspace root,
/// the drawer's resolver when one is installed, and the warning a call relays after its answer.
pub struct Store {
    pub ns: Vec<u8>,
    pub root: Vec<u8>,
    resolver: Option<Vec<u8>>,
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
                notice: std::cell::RefCell::new(Vec::new()),
            });
        }
        Ok(Store {
            ns,
            root,
            resolver: r,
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
            .env_remove("CTX_DIR")
            .stdin(Stdio::piped())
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
        if let Some(mut si) = child.stdin.take() {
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
    /// # Errors
    ///
    /// Returns [`Fail`] when a read fails or the get answer is malformed.
    pub fn get_many(&self, keys: &[&[u8]]) -> Result<Vec<Option<Vec<u8>>>, Fail> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        if keys.len() == 1 {
            return Ok(vec![self.get(keys[0])?]);
        }
        let ans = self.call(b"store.get", keys, b"")?;
        let malformed = || Fail {
            rc: 2,
            stderr: b"store.get: error: the get answer is malformed (ERR_STORAGE_READ)\n".to_vec(),
        };
        if ctx_storage::json::flatten(&ans).is_err() {
            return Err(malformed());
        }
        let mut out: Vec<Option<Vec<u8>>> = Vec::new();
        let mut pos = 0;
        while let Some(p) = find_bytes(&ans[pos..], b"\"key\":\"") {
            let start = pos + p + 7;
            let Some(q) = ans[start..].iter().position(|&c| c == b'"') else {
                break;
            };
            let after_key = start + q + 1;
            let next_key = find_bytes(&ans[after_key..], b"\"key\":\"")
                .map(|x| after_key + x)
                .unwrap_or(ans.len());
            let item = &ans[after_key..next_key];
            let value = find_bytes(item, b"\"value\":\"").map(|v| {
                let mut o = Vec::new();
                let mut i = v + 9;
                while i < item.len() {
                    if item[i] == b'\\' && i + 1 < item.len() {
                        match item[i + 1] {
                            b'n' => o.push(b'\n'),
                            b't' => o.push(b'\t'),
                            b'r' => o.push(b'\r'),
                            b'b' => o.push(8),
                            b'f' => o.push(12),
                            b'u' if i + 5 < item.len() => {
                                let h = &item[i + 2..i + 6];
                                if let Ok(s) = std::str::from_utf8(h) {
                                    if let Ok(n) = u32::from_str_radix(s, 16) {
                                        if let Some(c) = char::from_u32(n) {
                                            let mut buf = [0u8; 4];
                                            o.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
                                        }
                                    }
                                }
                                i += 6;
                                continue;
                            }
                            c => o.push(c),
                        }
                        i += 2;
                        continue;
                    }
                    if item[i] == b'"' {
                        break;
                    }
                    o.push(item[i]);
                    i += 1;
                }
                o
            });
            out.push(value);
            pos = next_key;
        }
        if out.len() != keys.len() {
            return Err(malformed());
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

    /// One all or nothing batch, the driver's own input grammar.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the resolver is absent or the driver refuses the batch.
    pub fn batch(&self, input: &[u8]) -> Result<(), Fail> {
        self.call(b"store.batch", &[], input).map(|_| ())
    }

    /// One value written raw under its key.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the resolver is absent or the driver refuses the write.
    pub fn put(&self, key: &[u8], value: &[u8]) -> Result<(), Fail> {
        self.call(b"store.put", &[key], value).map(|_| ())
    }

    /// The exact search over the namespace, every matching row: the mode and limit in argv,
    /// the query on stdin in the payload escape.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the resolver is absent or the driver refuses the search.
    pub fn search(&self, query: &[u8]) -> Result<Vec<u8>, Fail> {
        let input = q(&[b"query=", &ctx_storage::records::esc(query), b"\n"]);
        self.call(b"store.search", &[b"exact", b"0"], &input)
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
    /// its write belong together, in its own family, released on drop.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the lock folder cannot be made, its holder pid cannot be written,
    /// or the lock stays held past the timeout.
    pub fn lock(&self) -> Result<LibLock, Fail> {
        let dir = q(&[&self.root, b"/.contexture/tmp/locks/lib"]);
        if !mkdir_p(&dir) {
            return Err(Fail {
                rc: 2,
                stderr: q(&[
                    b"lib.lock: error: cannot create the library lock folder of '",
                    &self.ns,
                    b"' (ERR_STORAGE_WRITE)\n",
                ]),
            });
        }
        let lock = q(&[&dir, b"/", &self.ns, b".lock"]);
        let mut polls = 0;
        let mut missing = 0;
        while polls < 600 {
            if std::fs::create_dir(path_of(&lock)).is_ok() {
                if std::fs::write(
                    path_of(&q(&[&lock, b"/pid"])),
                    format!("{}\n", std::process::id()).as_bytes(),
                )
                .is_err()
                {
                    ctx_storage::sys::remove_tree(&lock);
                    return Err(Fail {
                        rc: 2,
                        stderr: q(&[
                            b"lib.lock: error: cannot write the library lock holder pid of '",
                            &self.ns,
                            b"' (ERR_STORAGE_WRITE)\n",
                        ]),
                    });
                }
                return Ok(LibLock { dir: lock });
            }
            let pid = std::fs::read(path_of(&q(&[&lock, b"/pid"]))).unwrap_or_default();
            let pid = pid.split(|&c| c == b'\n').next().unwrap_or_default();
            if pid.is_empty() || !pid.iter().all(u8::is_ascii_digit) {
                missing += 1;
                if missing >= 10 {
                    ctx_storage::sys::remove_tree(&lock);
                    missing = 0;
                    continue;
                }
            } else if alive_since(pid, &q(&[&lock, b"/pid"])) {
                missing = 0;
            } else {
                ctx_storage::sys::remove_tree(&lock);
                continue;
            }
            polls += 1;
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        Err(Fail {
            rc: 2,
            stderr: q(&[
                b"lib.lock: error: the library lock of '",
                &self.ns,
                b"' is held (60 s timeout) (ERR_STORAGE_LOCKED)\n",
            ]),
        })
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
        let out = c.output().map_err(|e| Fail {
            rc: spawn_rc(&e),
            stderr: q(&[b"store-data: error: ", e.to_string().as_bytes(), b"\n"]),
        })?;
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
pub struct LibLock {
    dir: Vec<u8>,
}

impl Drop for LibLock {
    fn drop(&mut self) {
        ctx_storage::sys::remove_tree(&self.dir);
    }
}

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

/// store_lib_ns: the caller's namespace, its script's path folded and walked to the nearest
/// folder holding a module manifest.
fn find_bytes(hay: &[u8], needle: &[u8]) -> Option<usize> {
    find_from(hay, needle, 0)
}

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

static CLEAN: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());
static TRAPS: Once = Once::new();

fn clean_now() {
    let mut c = CLEAN.lock().unwrap_or_else(|e| e.into_inner());
    for p in c.drain(..) {
        ctx_storage::sys::remove_tree(&p);
    }
}

fn on_signal(code: i32) -> ! {
    clean_now();
    ctx_storage::sys::exit_now(code)
}

fn arm() {
    TRAPS.call_once(|| ctx_storage::sys::on_signals(on_signal));
}

/// The run's scratch folder and locks, given back on every exit, a signal included.
pub struct Work {
    pub dir: Option<Vec<u8>>,
    root: Vec<u8>,
    locks: Vec<Vec<u8>>,
    scratch_root: Vec<u8>,
    made_dir: bool,
}

impl Work {
    /// The run's scratch and lock keeper for one workspace root: it arms the signal cleanup once
    /// and holds no folder or lock until the run asks for one.
    pub fn new(root: &[u8]) -> Work {
        arm();
        Work {
            dir: None,
            root: root.to_vec(),
            locks: Vec::new(),
            scratch_root: Vec::new(),
            made_dir: false,
        }
    }

    /// u_scratch: the verb's scratch root when ctx exported a writable one, else the
    /// workspace's .contexture/tmp.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the scratch root is not writable or its folder cannot be made.
    pub fn scratch(&mut self) -> Result<Vec<u8>, Fail> {
        if let Some(d) = &self.dir {
            return Ok(d.clone());
        }
        let mut base = env_bytes("CTX_SCRATCH_ROOT");
        if !base.is_empty() {
            mkdir_p(&base);
            if !is_dir(&base) || !ctx_storage::sys::writable(&base) {
                base.clear();
            }
        }
        if base.is_empty() {
            base = q(&[&self.root, b"/.contexture/tmp"]);
            mkdir_p(&base);
            if !is_dir(&base) || !ctx_storage::sys::writable(&base) {
                return Err(Fail { rc: 2, stderr: b"unit: error: the workspace scratch folder is not writable (ERR_STORAGE_WRITE)\n".to_vec() });
            }
        }
        let Some(d) = ctx_storage::sys::mktemp_dir(&q(&[&base, b"/unit."])) else {
            return Err(Fail { rc: 2, stderr: b"unit: error: cannot create the data script's scratch folder (ERR_STORAGE_WRITE)\n".to_vec() });
        };
        CLEAN
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(d.clone());
        self.dir = Some(d.clone());
        self.made_dir = true;
        Ok(d)
    }

    /// A file under the run's scratch folder.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the scratch folder cannot be made.
    pub fn file(&mut self, name: &[u8]) -> Result<Vec<u8>, Fail> {
        let d = self.scratch()?;
        Ok(q(&[&d, b"/", name]))
    }

    /// u_lock: the unit's lock folder, held from the read to the batch commit.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the lock folder cannot be made, its holder pid cannot be written,
    /// or the lock stays held past the timeout.
    pub fn lock(&mut self, unit: &[u8]) -> Result<(), Fail> {
        let tmp = q(&[&self.root, b"/.contexture/tmp"]);
        let dir = q(&[&tmp, b"/locks/unit"]);
        if !mkdir_p(&dir) {
            return Err(Fail {
                rc: 2,
                stderr: b"unit: error: cannot create the lock folder (ERR_STORAGE_WRITE)\n"
                    .to_vec(),
            });
        }
        let lock = q(&[&dir, b"/", unit, b".lock"]);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let mut missing = 0;
        while std::time::Instant::now() < deadline {
            if std::fs::create_dir(path_of(&lock)).is_ok() {
                if std::fs::write(
                    path_of(&q(&[&lock, b"/pid"])),
                    format!("{}\n", std::process::id()).as_bytes(),
                )
                .is_err()
                {
                    ctx_storage::sys::remove_tree(&lock);
                    return Err(Fail { rc: 2, stderr: b"unit: error: cannot write the unit lock holder pid (ERR_STORAGE_WRITE)\n".to_vec() });
                }
                CLEAN
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push(lock.clone());
                self.locks.push(lock);
                return Ok(());
            }
            let pid = std::fs::read(path_of(&q(&[&lock, b"/pid"]))).unwrap_or_default();
            let pid = pid.split(|&c| c == b'\n').next().unwrap_or_default();
            if pid.is_empty() || !pid.iter().all(u8::is_ascii_digit) {
                missing += 1;
                if missing >= 10 {
                    ctx_storage::sys::remove_tree(&lock);
                    missing = 0;
                    continue;
                }
            } else if alive_since(pid, &q(&[&lock, b"/pid"])) {
                missing = 0;
            } else {
                ctx_storage::sys::remove_tree(&lock);
                continue;
            }

            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        Err(Fail {
            rc: 2,
            stderr: q(&[
                b"unit: error: the unit lock of '",
                unit,
                b"' is held (60 s timeout) (ERR_STORAGE_LOCKED)\n",
            ]),
        })
    }

    pub fn unlock(&mut self, lock: &[u8]) {
        ctx_storage::sys::remove_tree(lock);
        {
            let mut c = CLEAN.lock().unwrap_or_else(|e| e.into_inner());
            c.retain(|p| p != lock);
        }
        self.locks.retain(|p| p != lock);
    }

    pub fn unlock_all(&mut self) {
        let locks = std::mem::take(&mut self.locks);
        for l in locks {
            self.unlock(&l);
        }
    }

    pub fn keep(&mut self) {
        let _ = &self.scratch_root;
        if self.made_dir {
            if let Some(d) = self.dir.take() {
                ctx_storage::sys::remove_scratch(&d);
                let mut c = CLEAN.lock().unwrap_or_else(|e| e.into_inner());
                c.retain(|p| p != &d);
            }
        }
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        self.unlock_all();
        self.keep();
    }
}
