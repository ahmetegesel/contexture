//! The private doorway's typed records: a record of the caller's own namespace, its shape the
//! field lines the module's data file declares, keyed by that file's pattern. record-put creates
//! only, record-set updates only, and record-check validates without writing; record-put and
//! record-set carry the same create and update conditions as put.

use std::io::{Read, Write};

use ctx_storage::fields::{self, Action};
use ctx_storage::flags;
use ctx_storage::records::{self, Record};
use ctx_storage::sys::q;

use super::{cond, fail, out, Call};

fn label(verb: &[u8]) -> Vec<u8> {
    q(&[b"record-", verb])
}

fn field_fail(f: &fields::FieldFail) -> i32 {
    fail(
        1,
        &q(&[
            &ctx_record::refusal::store_text_body(&f.kind, f.line),
            b" (",
            f.code.as_bytes(),
            b")",
        ]),
    )
}

fn decl(c: &Call) -> Result<fields::Decl, i32> {
    match fields::Decl::parse(&c.fields) {
        Ok(d) => Ok(d),
        Err(r) => Err(fail(
            1,
            &q(&[
                b"the data file's field lines refuse: ",
                &ctx_record::refusal::store_text_body(&r.kind, r.line),
                b" (ERR_INVALID_ARGUMENT)",
            ]),
        )),
    }
}

/// The write forms a call carries: the declared fields' actions and the reserved ref list's.
struct Forms {
    field: Vec<Action>,
    refs: Vec<Action>,
}

fn is_ref(a: &Action) -> bool {
    a.field() == b"ref"
}

/// The write forms in order, `--stdin=<field>` reading this program's whole stdin as the block.
fn forms(lbl: &[u8], args: &[Vec<u8>]) -> Result<Forms, i32> {
    let mut field = Vec::new();
    let mut refs = Vec::new();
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
                    ]),
                ));
            }
        };
        if f.is_empty() {
            return Err(fail(1, &q(&[lbl, b": argument '", a, b"' names no field"])));
        }
        if f.contains(&b'\n') || f.contains(&b'\t') || f.contains(&b'\r') {
            return Err(fail(
                1,
                &q(&[lbl, b": argument '", a, b"' names a malformed field"]),
            ));
        }
        let action = match op {
            b"unset" => Action::Unset(f.to_vec()),
            b"stdin" => {
                if block {
                    return Err(fail(
                        1,
                        b"one block per call: --stdin names a field already",
                    ));
                }
                block = true;
                let mut body = Vec::new();
                if std::io::stdin().read_to_end(&mut body).is_err() {
                    return Err(fail(2, b"cannot read the block on stdin"));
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
        if is_ref(&action) {
            refs.push(action);
        } else {
            field.push(action);
        }
    }
    Ok(Forms { field, refs })
}

/// lib_ref_ok: a full address, its owner a lowercase word, no blank, control byte, or quote.
fn ref_ok(v: &[u8]) -> bool {
    if v.iter().any(|&c| c <= 0x20 || c == b'"' || c == 0x7f) {
        return false;
    }
    let Some(h) = v.iter().position(|&c| c == b'#') else {
        return false;
    };
    if h == 0 || h + 1 == v.len() {
        return false;
    }
    let owner = &v[..h];
    (owner[0].is_ascii_lowercase() || owner[0].is_ascii_digit())
        && owner.iter().all(|&c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-')
        })
}

/// The ref actions applied to the old items, each added ref checked, its lines composed.
fn apply_refs(lbl: &[u8], actions: &[Action], old: &[Vec<u8>]) -> Result<Vec<u8>, i32> {
    let mut items = old.to_vec();
    for a in actions {
        match a {
            Action::Set(_, _) => {
                return Err(fail(
                    1,
                    &q(&[lbl, b": field 'ref' is a list: add or remove its items"]),
                ))
            }
            Action::Block(_, _) => {
                return Err(fail(
                    1,
                    &q(&[lbl, b": field 'ref' is a line field, not a block"]),
                ))
            }
            Action::Unset(_) => items.clear(),
            Action::Add(_, v) | Action::Remove(_, v) => {
                if v.is_empty() {
                    return Err(fail(
                        1,
                        &q(&[
                            lbl,
                            b": field 'ref': an empty value (unset removes a field)",
                        ]),
                    ));
                }
                if !records::utf8_ok(v) {
                    return Err(fail(
                        1,
                        &q(&[lbl, b": field 'ref': the value is not valid UTF-8"]),
                    ));
                }
                if matches!(a, Action::Add(_, _)) {
                    if !ref_ok(v) {
                        return Err(fail(
                            1,
                            &q(&[lbl, b": malformed ref '", v, b"': a reference is <owner>#<path>, one token without blanks, control characters, or double quotes"]),
                        ));
                    }
                    if items.iter().any(|x| x == v) {
                        return Err(fail(
                            1,
                            &q(&[lbl, b": field 'ref' already holds '", v, b"'"]),
                        ));
                    }
                    items.push(v.clone());
                } else {
                    if !items.iter().any(|x| x == v) {
                        return Err(fail(
                            1,
                            &q(&[lbl, b": field 'ref' holds no item '", v, b"'"]),
                        ));
                    }
                    items.retain(|x| x != v);
                }
            }
        }
    }
    let mut lines = Vec::new();
    for v in &items {
        lines.extend_from_slice(&q(&[b"ref: \"", &records::esc(v), b"\"\n"]));
    }
    Ok(lines)
}

/// The record's fields with its ref lines held apart: the core record bytes and the ref items.
fn split_refs(rec: &[u8]) -> (Vec<u8>, Vec<Vec<u8>>) {
    let Ok(r) = records::parse(rec) else {
        return (rec.to_vec(), Vec::new());
    };
    let refs = r.values(b"ref");
    let mut core = r;
    core.remove(b"ref");
    (core.emit(&[]), refs)
}

/// The declared field names and the built in ref, the JSON answer's list fields.
fn list_names(c: &Call) -> Vec<Vec<u8>> {
    let mut names = Vec::new();
    for fl in &c.fields {
        let words: Vec<&[u8]> = fl.split(|&c| c == b' ').filter(|w| !w.is_empty()).collect();
        if words.get(3).is_some_and(|w| *w == b"list") {
            if let Some(colon) = fl.iter().position(|&c| c == b':') {
                names.push(fl[..colon].to_vec());
            }
        }
    }
    names.push(b"ref".to_vec());
    names
}

/// The ref lines placed after the declared fields, before any other field.
fn compose(core: &[u8], ref_lines: &[u8], c: &Call) -> Vec<u8> {
    let Ok(rec) = records::parse(core) else {
        return core.to_vec();
    };
    let names: Vec<Vec<u8>> = c
        .fields
        .iter()
        .filter_map(|l| l.iter().position(|&x| x == b':').map(|p| l[..p].to_vec()))
        .collect();
    let mut out = Vec::new();
    let mut done = false;
    for f in &rec.fields {
        if !done && !names.iter().any(|n| n == &f.name) {
            out.extend_from_slice(ref_lines);
            done = true;
        }
        let one = Record {
            fields: vec![f.clone()],
        };
        out.extend_from_slice(&one.emit(&[]));
    }
    if !done {
        out.extend_from_slice(ref_lines);
    }
    out
}

fn today() -> Vec<u8> {
    ctx_storage::sys::local_time("%Y-%m-%d")
}

fn answer(c: &Call, key: &[u8], rec: &[u8]) {
    out(&q(&[
        b"{\"namespace\":",
        &records::jesc(&c.ns),
        b",\"key\":",
        &records::jesc(key),
        b",\"fingerprint\":\"",
        &ctx_storage::sha256::hex(rec),
        b"\"}\n",
    ]));
}

/// The stored record at the key, absent when the store holds none.
fn read(c: &Call, key: &[u8]) -> Result<Option<Vec<u8>>, i32> {
    match c.store(b"store.get", &[key], b"") {
        Ok(v) => Ok(Some(v)),
        Err(f) if cond::absent(&f) => Ok(None),
        Err(f) => {
            let _ = std::io::stderr().write_all(&f.stderr);
            Err(f.rc)
        }
    }
}

fn missing(key: &[u8], ns: &[u8]) -> i32 {
    let _ = std::io::stderr().write_all(&q(&[
        b"store.get: error: key '",
        key,
        b"' not found in namespace '",
        ns,
        b"' (ERR_ENTITY_NOT_FOUND)\n",
    ]));
    1
}

pub fn get(c: &Call, args: &[Vec<u8>]) -> i32 {
    let lbl = label(b"get");
    let (mut json, mut key) = (false, None);
    for a in args {
        match a.as_slice() {
            b"--json" => json = true,
            _ if a.first() == Some(&b'-') => {
                return fail(1, &q(&[&lbl, b": unknown argument '", a, b"' (--json)"]))
            }
            _ if key.is_some() => return fail(1, &q(&[&lbl, b": reads one key"])),
            _ => key = Some(a.clone()),
        }
    }
    let Some(key) = key else {
        return fail(1, &q(&[&lbl, b" takes the key"]));
    };
    let rec = match read(c, &key) {
        Ok(Some(v)) => v,
        Ok(None) => return missing(&key, &c.ns),
        Err(rc) => return rc,
    };
    if !json {
        out(&rec);
        return 0;
    }
    let parsed = records::parse(&rec).unwrap_or_default();
    let mut line = q(&[
        b"{\"namespace\":",
        &records::jesc(&c.ns),
        b",\"key\":",
        &records::jesc(&key),
        b",\"record\":",
    ]);
    line.extend_from_slice(&parsed.json(&list_names(c)));
    line.extend_from_slice(b"}\n");
    out(&line);
    0
}

pub fn put(c: &Call, args: &[Vec<u8>]) -> i32 {
    let lbl = label(b"put");
    let (forms, key) = match split_key(&lbl, args) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let d = match decl(c) {
        Ok(d) => d,
        Err(rc) => return rc,
    };
    let new = match fields::apply(&d, b"", &forms.field, &today()) {
        Ok(v) => v,
        Err(f) => return field_fail(&f),
    };
    let ref_lines = match apply_refs(&lbl, &forms.refs, &[]) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let rec = compose(&new, &ref_lines, c);
    match cond::write(c, b"put", &key, b"absent", &rec) {
        Ok(_) => {
            answer(c, &key, &rec);
            0
        }
        Err(f) => super::printed(f),
    }
}

pub fn set(c: &Call, args: &[Vec<u8>]) -> i32 {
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
                    return fail(1, &q(&[&lbl, b": --if-match is given twice"]));
                }
                expect = Some(m.to_vec());
            }
            _ => rest.push(a.clone()),
        }
    }
    let (forms, key) = match split_key(&lbl, &rest) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    if forms.field.is_empty() && forms.refs.is_empty() {
        return fail(1, &q(&[&lbl, b" takes at least one field flag"]));
    }
    let d = match decl(c) {
        Ok(d) => d,
        Err(rc) => return rc,
    };
    let Some(old) = (match read(c, &key) {
        Ok(v) => v,
        Err(rc) => return rc,
    }) else {
        return missing(&key, &c.ns);
    };
    let (old_core, old_refs) = split_refs(&old);
    let new = match fields::apply(&d, &old_core, &forms.field, &today()) {
        Ok(v) => v,
        Err(f) => return field_fail(&f),
    };
    let ref_lines = match apply_refs(&lbl, &forms.refs, &old_refs) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let rec = compose(&new, &ref_lines, c);
    let expect = expect.unwrap_or_else(|| ctx_storage::sha256::hex(&old));
    match cond::write(c, b"put", &key, &expect, &rec) {
        Ok(_) => {
            answer(c, &key, &rec);
            0
        }
        Err(f) => super::printed(f),
    }
}

pub fn check(c: &Call, args: &[Vec<u8>]) -> i32 {
    let lbl = label(b"check");
    let (forms, key) = match split_key(&lbl, args) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let d = match decl(c) {
        Ok(d) => d,
        Err(rc) => return rc,
    };
    let old = match read(c, &key) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let (old_core, old_refs) = match &old {
        Some(v) => split_refs(v),
        None => (Vec::new(), Vec::new()),
    };
    let new = match fields::apply(&d, &old_core, &forms.field, &today()) {
        Ok(v) => v,
        Err(f) => return field_fail(&f),
    };
    let ref_lines = match apply_refs(&lbl, &forms.refs, &old_refs) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let rec = compose(&new, &ref_lines, c);
    let state: &[u8] = if old.is_some() { b"update" } else { b"create" };
    out(&q(&[
        b"{\"namespace\":",
        &records::jesc(&c.ns),
        b",\"key\":",
        &records::jesc(&key),
        b",\"state\":\"",
        state,
        b"\",\"record\":",
        &records::jesc(&rec),
        b"}\n",
    ]));
    0
}

/// The key the write forms act on: the first argument, which is not a flag.
fn split_key(lbl: &[u8], args: &[Vec<u8>]) -> Result<(Forms, Vec<u8>), i32> {
    let Some(first) = args.first() else {
        return Err(fail(
            1,
            &q(&[lbl, b" takes the key first, then its write forms"]),
        ));
    };
    if first.first() == Some(&b'-') {
        return Err(fail(
            1,
            &q(&[lbl, b" takes the key first, then its write forms"]),
        ));
    }
    let forms = forms(lbl, &args[1..])?;
    Ok((forms, first.clone()))
}
