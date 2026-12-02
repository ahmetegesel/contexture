//! The private doorway's plain operations: get, put, list, delete, batch, scan, search, root, and
//! fields, each at the storage core's resolver with the caller's namespace, so every gate and
//! every driver answer reaches the program unchanged.

use std::io::{Read, Write};

use ctx_storage::sys::q;

use super::{cond, fail, out, Call};

pub fn get(c: &Call, args: &[Vec<u8>]) -> i32 {
    let (mut fingerprint, mut raw, mut keys) = (false, false, Vec::new());
    for a in args {
        match a.as_slice() {
            b"--fingerprint" => fingerprint = true,
            b"--raw" => raw = true,
            _ if a.first() == Some(&b'-') => {
                return fail(
                    1,
                    &q(&[b"get: unknown argument '", a, b"' (--fingerprint or --raw)"]),
                )
            }
            _ => keys.push(a.clone()),
        }
    }
    if keys.is_empty() {
        return fail(1, b"get takes one or more keys");
    }
    if fingerprint && raw {
        return fail(1, b"get: choose --fingerprint or --raw, not both");
    }
    if raw {
        if keys.len() != 1 {
            return fail(
                1,
                b"get --raw takes one key; its first line is the fingerprint",
            );
        }
        let v = match c.must(b"store.get", &[&keys[0]], b"") {
            Ok(v) => v,
            Err(rc) => return rc,
        };
        out(&q(&[
            b"fingerprint: ",
            &ctx_storage::sha256::hex(&v),
            b"\n",
        ]));
        out(&v);
        return 0;
    }
    if fingerprint {
        for key in &keys {
            let value = match c.store(b"store.get", &[key], b"") {
                Ok(v) => Some(v),
                Err(f) if cond::absent(&f) => None,
                Err(f) => {
                    let _ = std::io::stderr().write_all(&f.stderr);
                    return f.rc;
                }
            };
            let name = ctx_storage::records::jesc(key);
            match value {
                Some(v) => {
                    let fp = ctx_storage::sha256::hex(&v);
                    let field = if ctx_storage::records::utf8_ok(&v) {
                        q(&[b"\"value\":", &ctx_storage::records::jesc(&v)])
                    } else {
                        q(&[b"\"value_b64\":\"", &ctx_storage::records::b64(&v), b"\""])
                    };
                    out(&q(&[
                        b"{\"key\":",
                        &name,
                        b",\"fingerprint\":\"",
                        &fp,
                        b"\",",
                        &field,
                        b"}\n",
                    ]));
                }
                None => out(&q(&[
                    b"{\"key\":",
                    &name,
                    b",\"fingerprint\":\"absent\"}\n",
                ])),
            }
        }
        return 0;
    }
    let keys: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
    match c.must(b"store.get", &keys, b"") {
        Ok(v) => {
            out(&v);
            0
        }
        Err(rc) => rc,
    }
}

/// The condition a write carries: none, a fingerprint it was read at, or `absent` for a create
/// only write.
fn condition(args: &[Vec<u8>]) -> Result<(Vec<u8>, Option<Vec<u8>>), i32> {
    let mut key: Option<Vec<u8>> = None;
    let mut expect: Option<Vec<u8>> = None;
    for a in args {
        if let Some(m) = a.strip_prefix(b"--if-match=") {
            if expect.is_some() {
                return Err(fail(1, b"the write takes one --if-match"));
            }
            expect = Some(m.to_vec());
        } else if a.first() == Some(&b'-') {
            return Err(fail(
                1,
                &q(&[
                    b"unknown argument '",
                    a,
                    b"' (--if-match=<fingerprint>|absent)",
                ]),
            ));
        } else if key.is_some() {
            return Err(fail(1, b"the write names one key"));
        } else {
            key = Some(a.clone());
        }
    }
    match key {
        Some(k) => Ok((k, expect)),
        None => Err(fail(1, b"the write names the key")),
    }
}

fn cond_answer(r: Result<Vec<u8>, super::Fail>) -> i32 {
    match r {
        Ok(v) => {
            out(&v);
            0
        }
        Err(f) => super::printed(f),
    }
}

fn wrote(r: Result<Vec<u8>, i32>) -> i32 {
    match r {
        Ok(v) => {
            out(&v);
            0
        }
        Err(rc) => rc,
    }
}

pub fn put(c: &Call, args: &[Vec<u8>]) -> i32 {
    let (key, expect) = match condition(args) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    match expect {
        Some(expect) => cond_answer(cond::write_stdin(c, b"put", &key, &expect)),
        None => wrote(c.must_stdin(b"store.put", &[&key])),
    }
}

pub fn list(c: &Call, args: &[Vec<u8>]) -> i32 {
    if args.len() > 1 {
        return fail(1, b"list takes at most one key prefix");
    }
    let prefix = args.first().map(Vec::as_slice).unwrap_or_default();
    wrote(c.must(b"store.list", &[prefix], b""))
}

pub fn delete(c: &Call, args: &[Vec<u8>]) -> i32 {
    let (key, expect) = match condition(args) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    match expect {
        Some(expect) => cond_answer(cond::write(c, b"delete", &key, &expect, b"")),
        None => wrote(c.must(b"store.delete", &[&key], b"")),
    }
}

/// The batch wire read whole: the actions land together, and each action's `if-match` line
/// carries the fingerprint it was read at. The built in layout's driver reads the conditions;
/// an external driver is handed a wire whose one condition per action the core checked.
pub fn batch(c: &Call, args: &[Vec<u8>]) -> i32 {
    if !args.is_empty() {
        return fail(1, b"batch takes no argument (the actions are on stdin)");
    }
    let mut wire = Vec::new();
    if std::io::stdin().read_to_end(&mut wire).is_err() {
        return fail(2, b"batch cannot read the actions on stdin");
    }
    if c.builtin() {
        return wrote(c.must(b"store.batch", &[], &wire));
    }
    let conditions = match cond::wire_conditions(&wire) {
        Ok(v) => v,
        Err(f) => return super::printed(f),
    };
    if conditions.is_empty() {
        return wrote(c.must(b"store.batch", &[], &wire));
    }
    cond::batch_external(c, &wire, &conditions)
}

pub fn scan(c: &Call, args: &[Vec<u8>]) -> i32 {
    if !args.is_empty() {
        return fail(1, b"scan takes no argument");
    }
    wrote(c.must(b"store.scan", &[], b""))
}

pub fn search(c: &Call, args: &[Vec<u8>]) -> i32 {
    if args.len() != 1 {
        return fail(1, b"search takes one text");
    }
    let query = q(&[b"query=", &ctx_storage::records::esc(&args[0]), b"\n"]);
    wrote(c.must(b"store.search", &[b"exact", b"0"], &query))
}

/// The caller's declared folder relative to the workspace while the built in posix layout serves
/// it, empty under an external driver, whose own layout is not the drawer's.
pub fn root(c: &Call, args: &[Vec<u8>]) -> i32 {
    if !args.is_empty() {
        return fail(1, b"root takes no argument");
    }
    let root: &[u8] = if c.builtin() { &c.decl.root } else { b"" };
    out(&q(&[
        b"{\"namespace\":",
        &ctx_storage::records::jesc(&c.ns),
        b",\"root\":",
        &ctx_storage::records::jesc(root),
        b"}\n",
    ]));
    0
}

/// The declared field lines, the shape record-put, record-set, and record-check check against.
pub fn fields(c: &Call, args: &[Vec<u8>]) -> i32 {
    if !args.is_empty() {
        return fail(1, b"fields takes no argument");
    }
    let mut line = q(&[
        b"{\"namespace\":",
        &ctx_storage::records::jesc(&c.ns),
        b",\"fields\":[",
    ]);
    for (i, f) in c.fields.iter().enumerate() {
        if i > 0 {
            line.push(b',');
        }
        line.extend_from_slice(&ctx_storage::records::jesc(f));
    }
    line.extend_from_slice(b"]}\n");
    out(&line);
    0
}
