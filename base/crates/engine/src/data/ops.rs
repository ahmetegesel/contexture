//! The private doorway's plain operations: get, put, list, delete, batch, scan, search, root, and
//! fields, each decided by the pure core and carried by the shared loop as the store contract's
//! own call over the caller's namespace, so every gate and every driver answer reaches the program
//! unchanged. The app keeps the flags and makes today's bytes from the answer as data.

use std::io::Read;

use ctx_core::contract::{Answer, DataAnswer, Fingerprint, Key};
use ctx_core::job::{Caller, DataJob, DataOp, GetForm, Job};
use ctx_loop::store::Store;
use ctx_record::data_door;
use ctx_storage::flags;
use ctx_storage::sys::q;

use crate::stream::Output;

use super::{cond, fail, out, Call};

/// One operation through the pure core and the shared loop, its answer as data; a refusal prints
/// byte for byte as the storage worded it.
fn run(c: &Call, op: DataOp, sink: &mut Output) -> Result<DataAnswer, i32> {
    let job = Job::Data(DataJob {
        caller: Caller::given(c.ns.clone()),
        namespace: c.ns.clone(),
        op,
    });
    let store = Store::open(&c.inputs.root, &c.ns);
    match data_door::run(store, c.inputs.who, &job) {
        Ok(done) => match done.answer {
            Answer::Data(data) => Ok(data),
            _ => Err(2),
        },
        Err(f) => {
            sink.err(&f.stderr);
            Err(f.rc)
        }
    }
}

/// One operation's answer printed by [`render`], or its refusal's code.
fn done(c: &Call, op: DataOp, sink: &mut Output) -> i32 {
    match run(c, op, sink) {
        Ok(data) => render(&data, sink),
        Err(rc) => rc,
    }
}

/// Today's answer bytes for the data the core decided.
fn render(data: &DataAnswer, sink: &mut Output) -> i32 {
    match data {
        DataAnswer::Bytes(bytes) => {
            out(bytes, sink);
            0
        }
        DataAnswer::Fingerprints(entries) => {
            for e in entries {
                let name = ctx_storage::records::jesc(e.key.as_bytes());
                match &e.value {
                    Some(v) => {
                        let fp = ctx_storage::sha256::hex(v);
                        let field = if ctx_storage::records::utf8_ok(v) {
                            q(&[b"\"value\":", &ctx_storage::records::jesc(v)])
                        } else {
                            q(&[b"\"value_b64\":\"", &ctx_storage::records::b64(v), b"\""])
                        };
                        out(
                            &q(&[
                                b"{\"key\":",
                                &name,
                                b",\"fingerprint\":\"",
                                &fp,
                                b"\",",
                                &field,
                                b"}\n",
                            ]),
                            sink,
                        );
                    }
                    None => out(
                        &q(&[b"{\"key\":", &name, b",\"fingerprint\":\"absent\"}\n"]),
                        sink,
                    ),
                }
            }
            0
        }
        DataAnswer::Written {
            namespace,
            key: Some(key),
            ..
        } => {
            out(
                &q(&[
                    b"{\"namespace\":",
                    &ctx_storage::records::jesc(namespace),
                    b",\"key\":",
                    &ctx_storage::records::jesc(key.as_bytes()),
                    b"}\n",
                ]),
                sink,
            );
            0
        }
        DataAnswer::Written {
            namespace,
            key: None,
            actions: Some(n),
        } => {
            out(
                &q(&[
                    b"{\"namespace\":",
                    &ctx_storage::records::jesc(namespace),
                    b",\"actions\":",
                    n.to_string().as_bytes(),
                    b"}\n",
                ]),
                sink,
            );
            0
        }
        DataAnswer::Root { namespace, root } => {
            out(
                &q(&[
                    b"{\"namespace\":",
                    &ctx_storage::records::jesc(namespace),
                    b",\"root\":",
                    &ctx_storage::records::jesc(root),
                    b"}\n",
                ]),
                sink,
            );
            0
        }
        DataAnswer::Fields { namespace, fields } => {
            let mut line = q(&[
                b"{\"namespace\":",
                &ctx_storage::records::jesc(namespace),
                b",\"fields\":[",
            ]);
            for (i, f) in fields.iter().enumerate() {
                if i > 0 {
                    line.push(b',');
                }
                line.extend_from_slice(&ctx_storage::records::jesc(f));
            }
            line.extend_from_slice(b"]}\n");
            out(&line, sink);
            0
        }
        DataAnswer::Written { .. } => 2,
        // the record operations' answers render in the record module, never through the plain
        // door's renderer
        _ => 2,
    }
}

/// This program's whole stdin, held by the app as the write's value or the batch's wire.
fn stdin_bytes() -> (Vec<u8>, bool) {
    let mut body = Vec::new();
    let ok = std::io::stdin().read_to_end(&mut body).is_ok();
    (body, ok)
}

pub fn get(c: &Call, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let (mut fingerprint, mut raw, mut keys) = (false, false, Vec::new());
    const FLAGS: &[flags::Flag] = &[flags::word(b"fingerprint"), flags::word(b"raw")];
    let mut rd = flags::Reader::new(FLAGS, args);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"fingerprint",
                value: None,
                ..
            }) => fingerprint = true,
            Ok(flags::Item::Flag {
                name: b"raw",
                value: None,
                ..
            }) => raw = true,
            Ok(flags::Item::Word(w)) => keys.push(w.to_vec()),
            Ok(flags::Item::Short(s)) => {
                return fail(
                    1,
                    &q(&[b"get: unknown argument '", s, b"' (--fingerprint or --raw)"]),
                    sink,
                );
            }
            Ok(flags::Item::Flag { raw, .. }) | Err(raw) => {
                return fail(
                    1,
                    &q(&[
                        b"get: unknown argument '",
                        raw,
                        b"' (--fingerprint or --raw)",
                    ]),
                    sink,
                );
            }
        }
    }
    if keys.is_empty() {
        return fail(1, b"get takes one or more keys", sink);
    }
    if fingerprint && raw {
        return fail(1, b"get: choose --fingerprint or --raw, not both", sink);
    }
    let keys: Vec<Key> = keys.into_iter().map(Key::new).collect();
    if raw {
        if keys.len() != 1 {
            return fail(
                1,
                b"get --raw takes one key; its first line is the fingerprint",
                sink,
            );
        }
        return match run(
            c,
            DataOp::Get {
                form: GetForm::Raw,
                keys,
            },
            sink,
        ) {
            Ok(DataAnswer::Bytes(value)) => {
                out(
                    &q(&[b"fingerprint: ", &ctx_storage::sha256::hex(&value), b"\n"]),
                    sink,
                );
                out(&value, sink);
                0
            }
            Ok(_) => 2,
            Err(rc) => rc,
        };
    }
    if fingerprint {
        // one single-key job per key in the caller's order, each answer printed as it comes, so a
        // mid-list storage failure keeps the earlier keys' lines and returns its own code
        for key in keys {
            let rc = done(
                c,
                DataOp::Get {
                    form: GetForm::Fingerprints,
                    keys: vec![key],
                },
                sink,
            );
            if rc != 0 {
                return rc;
            }
        }
        return 0;
    }
    done(
        c,
        DataOp::Get {
            form: GetForm::Bytes,
            keys,
        },
        sink,
    )
}

/// The condition a write carries: none, a fingerprint it was read at, or `absent` for a create
/// only write.
fn condition(args: &[Vec<u8>], sink: &mut Output) -> Result<(Vec<u8>, Option<Vec<u8>>), i32> {
    let mut key: Option<Vec<u8>> = None;
    let mut expect: Option<Vec<u8>> = None;
    const FLAGS: &[flags::Flag] = &[flags::value(b"if-match")];
    let mut rd = flags::Reader::new(FLAGS, args);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"if-match",
                value: Some(m),
                ..
            }) => {
                if expect.is_some() {
                    return Err(fail(1, b"the write takes one --if-match", sink));
                }
                expect = Some(m.to_vec());
            }
            Ok(flags::Item::Word(w)) => {
                if key.is_some() {
                    return Err(fail(1, b"the write names one key", sink));
                }
                key = Some(w.to_vec());
            }
            Ok(flags::Item::Short(s)) => {
                return Err(fail(
                    1,
                    &q(&[
                        b"unknown argument '",
                        s,
                        b"' (--if-match=<fingerprint>|absent)",
                    ]),
                    sink,
                ));
            }
            Ok(flags::Item::Flag { raw, .. }) | Err(raw) => {
                return Err(fail(
                    1,
                    &q(&[
                        b"unknown argument '",
                        raw,
                        b"' (--if-match=<fingerprint>|absent)",
                    ]),
                    sink,
                ));
            }
        }
    }
    match key {
        Some(k) => Ok((k, expect)),
        None => Err(fail(1, b"the write names the key", sink)),
    }
}

fn fingerprint(expect: Option<Vec<u8>>) -> Option<Fingerprint> {
    expect.map(Fingerprint::new)
}

pub fn put(c: &Call, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let (key, expect) = match condition(args, sink) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let (value, _) = stdin_bytes();
    done(
        c,
        DataOp::Put {
            key: Key::new(key),
            expect: fingerprint(expect),
            value,
        },
        sink,
    )
}

pub fn list(c: &Call, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if args.len() > 1 {
        return fail(1, b"list takes at most one key prefix", sink);
    }
    let prefix = args.first().cloned().unwrap_or_default();
    done(
        c,
        DataOp::List {
            prefix: Key::new(prefix),
        },
        sink,
    )
}

pub fn delete(c: &Call, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let (key, expect) = match condition(args, sink) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    done(
        c,
        DataOp::Delete {
            key: Key::new(key),
            expect: fingerprint(expect),
        },
        sink,
    )
}

/// The batch wire read whole: the actions land together, and each action's `if-match` line
/// carries the fingerprint it was read at. The built in layout's driver reads the conditions; an
/// external driver is handed the same wire after the core has checked its condition lines' shape,
/// so the driver checks every condition under its namespace lock and a driver that serves no
/// condition refuses the line instead of landing the batch without it.
pub fn batch(c: &Call, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if !args.is_empty() {
        return fail(
            1,
            b"batch takes no argument (the actions are on stdin)",
            sink,
        );
    }
    let (wire, ok) = stdin_bytes();
    if !ok {
        return fail(2, b"batch cannot read the actions on stdin", sink);
    }
    if !c.builtin() {
        if let Err(f) = cond::wire_conditions(&wire) {
            return super::printed(f, sink);
        }
    }
    done(c, DataOp::Batch { wire }, sink)
}

pub fn scan(c: &Call, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if !args.is_empty() {
        return fail(1, b"scan takes no argument", sink);
    }
    done(c, DataOp::Scan, sink)
}

pub fn search(c: &Call, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if args.len() != 1 {
        return fail(1, b"search takes one text", sink);
    }
    done(
        c,
        DataOp::Search {
            text: args[0].clone(),
        },
        sink,
    )
}

/// The caller's declared folder relative to the workspace while the built in posix layout serves
/// it, empty under an external driver, whose own layout is not the drawer's.
pub fn root(c: &Call, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if !args.is_empty() {
        return fail(1, b"root takes no argument", sink);
    }
    done(
        c,
        DataOp::Root {
            root: c.decl.root.clone(),
            builtin: c.builtin(),
        },
        sink,
    )
}

/// The declared field lines, the shape record-put, record-set, and record-check check against.
pub fn fields(c: &Call, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if !args.is_empty() {
        return fail(1, b"fields takes no argument", sink);
    }
    done(
        c,
        DataOp::Fields {
            fields: c.fields.clone(),
        },
        sink,
    )
}
