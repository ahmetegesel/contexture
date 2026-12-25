//! The private doorway's typed records: a record of the caller's own namespace, its shape the
//! field lines the module's data file declares, keyed by that file's pattern. record-put creates
//! only, record-set updates only, and record-check validates without writing; record-put and
//! record-set carry the same create and update conditions as put. The four operations are the
//! store verbs' own record decisions, called in the pure core and carried by the shared loop: the
//! app keeps the arguments, the conditional write's guard, and today's bytes.

use std::io::Read;

use ctx_core::contract::{Answer, DataAnswer, Fingerprint, Key};
use ctx_core::job::{Caller, DataJob, DataOp, Job};
use ctx_core::store_text::{list_names, parse as parse_record, Action};
use ctx_loop::store::Store;
use ctx_record::data_door;
use ctx_storage::flags;
use ctx_storage::records;
use ctx_storage::sys::q;

use crate::stream::Output;

use super::{fail, out, Call};

fn label(verb: &[u8]) -> Vec<u8> {
    q(&[b"record-", verb])
}

/// The write forms in order, `--stdin=<field>` reading this program's whole stdin as the block.
fn forms(lbl: &[u8], args: &[Vec<u8>], sink: &mut Output) -> Result<Vec<Action>, i32> {
    let mut actions = Vec::new();
    let mut block = false;
    for a in args {
        let (op, f, v): (&[u8], &[u8], &[u8]) = match flags::classify(a) {
            flags::Kind::Flag {
                name: b"unset",
                value: Some(v),
            } => (b"unset", v, b""),
            flags::Kind::Flag {
                name: b"stdin",
                value: Some(v),
            } => (b"stdin", v, b""),
            flags::Kind::Flag { name, value } if name.starts_with(b"add-") => {
                (b"add", &name[4..], value.unwrap_or_default())
            }
            flags::Kind::Flag { name, value } if name.starts_with(b"remove-") => {
                (b"remove", &name[7..], value.unwrap_or_default())
            }
            flags::Kind::Flag {
                name,
                value: Some(v),
            } => (b"set", name, v),
            _ => {
                return Err(fail(
                    1,
                    &q(&[
                        lbl,
                        b": unknown argument '",
                        a,
                        b"' (a write takes --<field>=<value>, --add-<field>=<item>, --remove-<field>=<item>, --unset=<field>, --stdin=<field>, --add-ref=<ref>, --remove-ref=<ref>, or --unset=ref)",
                    ]), sink));
            }
        };
        if f.is_empty() {
            return Err(fail(
                1,
                &q(&[lbl, b": argument '", a, b"' names no field"]),
                sink,
            ));
        }
        if f.contains(&b'\n') || f.contains(&b'\t') || f.contains(&b'\r') {
            return Err(fail(
                1,
                &q(&[lbl, b": argument '", a, b"' names a malformed field"]),
                sink,
            ));
        }
        let action = match op {
            b"unset" => Action::Unset(f.to_vec()),
            b"stdin" => {
                if block {
                    return Err(fail(
                        1,
                        b"one block per call: --stdin names a field already",
                        sink,
                    ));
                }
                block = true;
                let mut body = Vec::new();
                if std::io::stdin().read_to_end(&mut body).is_err() {
                    return Err(fail(2, b"cannot read the block on stdin", sink));
                }
                if body.last() == Some(&b'\n') {
                    body.pop();
                }
                Action::Block(f.to_vec(), body)
            }
            b"add" => Action::Add(f.to_vec(), v.to_vec()),
            b"remove" => Action::Remove(f.to_vec(), v.to_vec()),
            _ => Action::Set(f.to_vec(), v.to_vec()),
        };
        actions.push(action);
    }
    Ok(actions)
}

/// One operation through the pure core and the shared loop, its answer as data; a refusal prints
/// byte for byte as the storage or the one renderer worded it.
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

/// Today's answer bytes for the record the core decided.
fn render(data: &DataAnswer, sink: &mut Output) -> i32 {
    match data {
        DataAnswer::RecordWritten {
            namespace,
            key,
            record,
        } => {
            out(
                &q(&[
                    b"{\"namespace\":",
                    &records::jesc(namespace),
                    b",\"key\":",
                    &records::jesc(key.as_bytes()),
                    b",\"fingerprint\":\"",
                    &ctx_storage::sha256::hex(record),
                    b"\"}\n",
                ]),
                sink,
            );
            0
        }
        DataAnswer::RecordChecked {
            namespace,
            key,
            state,
            record,
        } => {
            out(
                &q(&[
                    b"{\"namespace\":",
                    &records::jesc(namespace),
                    b",\"key\":",
                    &records::jesc(key.as_bytes()),
                    b",\"state\":\"",
                    state,
                    b"\",\"record\":",
                    &records::jesc(record),
                    b"}\n",
                ]),
                sink,
            );
            0
        }
        _ => 2,
    }
}

/// The key the write forms act on: the first argument, which is not a flag.
fn split_key(
    lbl: &[u8],
    args: &[Vec<u8>],
    sink: &mut Output,
) -> Result<(Vec<Action>, Vec<u8>), i32> {
    let Some(first) = args.first() else {
        return Err(fail(
            1,
            &q(&[lbl, b" takes the key first, then its write forms"]),
            sink,
        ));
    };
    if first.first() == Some(&b'-') {
        return Err(fail(
            1,
            &q(&[lbl, b" takes the key first, then its write forms"]),
            sink,
        ));
    }
    let forms = forms(lbl, &args[1..], sink)?;
    Ok((forms, first.clone()))
}

pub fn get(c: &Call, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let lbl = label(b"get");
    let (mut json, mut key) = (false, None);
    for a in args {
        match a.as_slice() {
            b"--json" => json = true,
            _ if a.first() == Some(&b'-') => {
                return fail(
                    1,
                    &q(&[&lbl, b": unknown argument '", a, b"' (--json)"]),
                    sink,
                )
            }
            _ if key.is_some() => return fail(1, &q(&[&lbl, b": reads one key"]), sink),
            _ => key = Some(a.clone()),
        }
    }
    let Some(key) = key else {
        return fail(1, &q(&[&lbl, b" takes the key"]), sink);
    };
    match run(
        c,
        DataOp::RecordGet {
            key: Key::new(key.clone()),
        },
        sink,
    ) {
        Ok(DataAnswer::RecordGot {
            namespace,
            key: stored,
            record,
        }) => {
            if !json {
                out(&record, sink);
                return 0;
            }
            let parsed = parse_record(&record).unwrap_or_default();
            let mut line = q(&[
                b"{\"namespace\":",
                &records::jesc(&namespace),
                b",\"key\":",
                &records::jesc(stored.as_bytes()),
                b",\"record\":",
            ]);
            line.extend_from_slice(&parsed.json(&list_names(&c.fields)));
            line.extend_from_slice(b"}\n");
            out(&line, sink);
            0
        }
        Ok(_) => 2,
        Err(rc) => rc,
    }
}

pub fn put(c: &Call, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let lbl = label(b"put");
    let (actions, key) = match split_key(&lbl, args, sink) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    done(
        c,
        DataOp::RecordPut {
            key: Key::new(key),
            fields: c.fields.clone(),
            actions,
            now: c.inputs.now.clone(),
            date: c.inputs.date.clone(),
        },
        sink,
    )
}

pub fn set(c: &Call, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let lbl = label(b"set");
    let mut expect: Option<Vec<u8>> = None;
    let mut rest: Vec<Vec<u8>> = Vec::new();
    for a in args {
        match flags::classify(a) {
            flags::Kind::Flag {
                name: b"if-match",
                value: Some(m),
            } => {
                if expect.is_some() {
                    return fail(1, &q(&[&lbl, b": --if-match is given twice"]), sink);
                }
                expect = Some(m.to_vec());
            }
            _ => rest.push(a.clone()),
        }
    }
    let (actions, key) = match split_key(&lbl, &rest, sink) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    if actions.is_empty() {
        return fail(1, &q(&[&lbl, b" takes at least one field flag"]), sink);
    }
    done(
        c,
        DataOp::RecordSet {
            key: Key::new(key),
            fields: c.fields.clone(),
            actions,
            expect: expect.map(Fingerprint::new),
            now: c.inputs.now.clone(),
            date: c.inputs.date.clone(),
        },
        sink,
    )
}

pub fn check(c: &Call, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let lbl = label(b"check");
    let (actions, key) = match split_key(&lbl, args, sink) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    done(
        c,
        DataOp::RecordCheck {
            key: Key::new(key),
            fields: c.fields.clone(),
            actions,
            now: c.inputs.now.clone(),
            date: c.inputs.date.clone(),
        },
        sink,
    )
}
