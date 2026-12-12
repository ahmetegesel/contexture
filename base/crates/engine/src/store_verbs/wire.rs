//! The wire the store verbs share: the one namespace, the container declaration read into its
//! typed fields, the record grammar's writes checked against it, and the refusal lines.

use std::io::Write;

use ctx_record::store::{Fail, Store};
use ctx_storage::fields::{self, Action, Decl};
use ctx_storage::records::{self, Field, Record};

pub const NS: &[u8] = b"store";

pub const CONTAINERS: &[u8] = b"containers";

/// The containers container's fixed declaration.
pub const CONTAINERS_DECL: &[&[u8]] = &[
    b"description: required line",
    b"minting: required line one-of given|generated",
    b"fields: optional line list",
];

pub fn out(b: &[u8]) {
    if let Err(e) = ctx_storage::sys::stdout_writer().and_then(|mut o| o.write_all(b)) {
        if e.kind() == std::io::ErrorKind::BrokenPipe && ctx_storage::entry::pipe_kills() {
            ctx_storage::sys::die_by(13);
        }
    }
}

pub fn line(b: &[u8]) {
    let _ = std::io::stderr().write_all(&[b, b"\n"].concat());
}

pub fn cat(parts: &[&[u8]]) -> Vec<u8> {
    let mut v = Vec::new();
    for p in parts {
        v.extend_from_slice(p);
    }
    v
}

/// `<label>: error: <message> (<code>)`, rc 1 or 2.
pub fn fail(label: &[u8], rc: i32, code: &[u8], message: &[u8]) -> i32 {
    line(&crate::refuse::body(label, Some(code), message));
    rc
}

/// A library refusal re-framed under the verb's name: its `<function>: error: ` prefix
/// dropped, its code kept.
pub fn frame(label: &[u8], f: &Fail) -> i32 {
    let first = f.stderr.split(|&c| c == b'\n').next().unwrap_or_default();
    let msg = match first.windows(9).position(|w| w == b": error: ") {
        Some(p) => &first[p + 9..],
        None => first,
    };
    line(&cat(&[label, b": error: ", msg]));
    f.rc
}

/// The store grammar's refusal under the verb's label: the one renderer makes the sentence, the
/// grammar's own code chooses the exit class.
pub fn grammar(label: &[u8], e: &ctx_core::store_text::StoreTextError) -> i32 {
    fail(
        label,
        1,
        e.code.as_bytes(),
        &ctx_record::refusal::store_text_body(&e.kind, e.line),
    )
}

/// The verb's scratch-write refusal the shell printed when it could not stage a value.
pub fn scratch(label: &[u8], rc: i32, code: &[u8], message: &[u8]) -> i32 {
    fail(label, rc, code, message)
}

pub fn word_ok(v: &[u8]) -> bool {
    !v.is_empty()
        && v[0].is_ascii_alphanumeric()
        && v.iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

pub fn lower(v: &[u8]) -> Vec<u8> {
    v.iter().map(|c| c.to_ascii_lowercase()).collect()
}

/// The `store_lib_escape` a refusal names a raw value with.
pub fn escape(v: &[u8]) -> Vec<u8> {
    records::esc(v)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum State {
    Absent,
    Live,
    Dropped,
}

/// A container's declaration record as the store reads it.
pub struct Loaded {
    pub state: State,
    pub record: Record,
    pub minting: Vec<u8>,
    pub field_lines: Vec<Vec<u8>>,
}

/// One key's value, or None when it is absent.
///
/// # Errors
///
/// The refusal's exit code, its line framed with the caller's label: the store cannot be read.
pub fn fetch(store: &Store, key: &[u8], label: &[u8]) -> Result<Option<Vec<u8>>, i32> {
    match store.get(key) {
        Ok(v) => Ok(v),
        Err(f) => Err(frame(label, &f)),
    }
}

/// The keys under a prefix, in the driver's order.
///
/// # Errors
///
/// The refusal's exit code, its line framed with the caller's label: the store cannot be read.
pub fn keys(store: &Store, prefix: &[u8], label: &[u8]) -> Result<Vec<Vec<u8>>, i32> {
    match store.list_checked(prefix) {
        Ok(v) => Ok(v),
        Err(f) => Err(frame(label, &f)),
    }
}

/// The declaration of `name`, its state, its minting, and its field lines.
///
/// # Errors
///
/// The refusal's exit code, its line framed with the caller's label: the stored declaration
/// cannot be read or is malformed. An undeclared container is Ok with the Absent state.
pub fn decl_load(store: &Store, name: &[u8], label: &[u8]) -> Result<Loaded, i32> {
    let Some(raw) = fetch(store, &cat(&[CONTAINERS, b"/", name]), label)? else {
        return Ok(Loaded {
            state: State::Absent,
            record: Record::default(),
            minting: Vec::new(),
            field_lines: Vec::new(),
        });
    };
    let rec = match records::parse(&raw) {
        Ok(r) => r,
        Err(e) => {
            return Err(grammar(label, &e));
        }
    };
    let minting = rec.value(b"minting");
    let field_lines = rec.values(b"fields");
    let state = if rec.value(b"state") == b"dropped" {
        State::Dropped
    } else {
        State::Live
    };
    Ok(Loaded {
        state,
        record: rec,
        minting,
        field_lines,
    })
}

/// The declaration the container's field lines name.
///
/// # Errors
///
/// The refusal's exit code, its line framed with the caller's label: a field line is malformed.
pub fn decl_of(l: &Loaded, label: &[u8]) -> Result<Decl, i32> {
    match Decl::parse(&l.field_lines) {
        Ok(d) => Ok(d),
        Err(r) => Err(grammar(label, &r)),
    }
}

/// Whether the container's field lines parse.
///
/// # Errors
///
/// The refusal's exit code, its line framed with the caller's label: a field line is malformed.
pub fn decl_fields_check(l: &Loaded, label: &[u8]) -> Result<(), i32> {
    decl_of(l, label).map(|_| ())
}

/// The record's write forms with its declared fields applied.
///
/// # Errors
///
/// The refusal's exit code, its line framed with the caller's label: a field is missing, unknown,
/// or breaks its declared name.
pub fn effective(l: &Loaded, rec: &[u8], label: &[u8]) -> Result<Vec<u8>, i32> {
    let d = decl_of(l, label)?;
    fields::effective(&d, rec).map_err(|f| grammar(label, &f))
}

/// The record's write form with a set of checked field actions applied.
///
/// # Errors
///
/// The refusal's exit code, its line framed with the caller's label: a field is malformed, a
/// required field is missing, or the write form is invalid.
pub fn apply(
    l: &Loaded,
    old: &[u8],
    actions: &[Action],
    today: &[u8],
    label: &[u8],
) -> Result<Vec<u8>, i32> {
    let d = decl_of(l, label)?;
    fields::apply(&d, old, actions, today).map_err(|f| grammar(label, &f))
}

/// The declared list fields and the built in ref, blank separated outputs aside.
pub fn list_names(l: &Loaded) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for fl in &l.field_lines {
        let words: Vec<&[u8]> = fl.split(|&c| c == b' ').filter(|w| !w.is_empty()).collect();
        if words.get(3).is_some_and(|w| *w == b"list") {
            if let Some(colon) = fl.iter().position(|&c| c == b':') {
                out.push(fl[..colon].to_vec());
            }
        }
    }
    out.push(b"ref".to_vec());
    out
}

/// The declared field names, blank separated.
pub fn declared_names(l: &Loaded) -> Vec<u8> {
    let mut o = Vec::new();
    for fl in &l.field_lines {
        if let Some(colon) = fl.iter().position(|&c| c == b':') {
            o.extend_from_slice(&fl[..colon]);
            o.push(b' ');
        }
    }
    o
}

/// The ref lines placed after the declared fields, before any other field.
pub fn compose(core: &[u8], ref_lines: &[u8], l: &Loaded) -> Vec<u8> {
    let Ok(rec) = records::parse(core) else {
        return core.to_vec();
    };
    let names = declared_names(l);
    let list: Vec<Vec<u8>> = names
        .split(|&c| c == b' ')
        .filter(|n| !n.is_empty())
        .map(|n| n.to_vec())
        .collect();
    let mut out = Vec::new();
    let mut done = false;
    for f in &rec.fields {
        if !done && !list.iter().any(|n| n == &f.name) {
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

/// The stored record with its ref lines held apart: (core, refs).
pub fn split_refs(rec: &[u8]) -> (Vec<u8>, Vec<Vec<u8>>) {
    let Ok(r) = records::parse(rec) else {
        return (rec.to_vec(), Vec::new());
    };
    let refs = r.values(b"ref");
    let mut core = r;
    core.remove(b"ref");
    (core.emit(&[]), refs)
}

/// The declaration with the lines added after the ids it already retired, its owner beside
/// them, and its state last.
pub fn retire_into(l: &Loaded, added: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut retired = Vec::new();
    let mut owner = Vec::new();
    let mut state = Vec::new();
    for f in &l.record.fields {
        match f.name.as_slice() {
            b"retired" => retired.push(f.clone()),
            b"owner" => owner.push(f.clone()),
            b"state" => state.push(f.clone()),
            _ => {
                let one = Record {
                    fields: vec![f.clone()],
                };
                out.extend_from_slice(&one.emit(&[]));
            }
        }
    }
    let one = Record { fields: retired };
    out.extend_from_slice(&one.emit(&[]));
    out.extend_from_slice(added);
    let one = Record { fields: owner };
    out.extend_from_slice(&one.emit(&[]));
    let one = Record { fields: state };
    out.extend_from_slice(&one.emit(&[]));
    out
}

pub fn retired_has(l: &Loaded, id: &[u8]) -> bool {
    let want = lower(id);
    l.record.values(b"retired").iter().any(|v| lower(v) == want)
}

/// A case twin of a record id in its container: the key holding the same id in another case, or
/// None.
///
/// # Errors
///
/// The refusal's exit code, its line framed with the caller's label: the container's keys cannot
/// be listed.
pub fn twin_of(
    store: &Store,
    container: &[u8],
    id: &[u8],
    label: &[u8],
) -> Result<Option<Vec<u8>>, i32> {
    let listing = keys(store, &cat(&[container, b"/"]), label)?;
    let want = lower(id);
    for k in listing {
        let tail = k
            .as_slice()
            .strip_prefix(&cat(&[container, b"/"])[..])
            .unwrap_or(&k);
        if lower(tail) == want {
            return Ok(Some(tail.to_vec()));
        }
    }
    Ok(None)
}

/// The stored declaration's fields kept when a declaration is composed: its retired ids, its
/// owner, and its state when a live declaration changes.
pub fn system_record(l: &Loaded) -> Vec<u8> {
    let keep: Vec<Field> = l
        .record
        .fields
        .iter()
        .filter(|f| matches!(f.name.as_slice(), b"retired" | b"owner" | b"state"))
        .cloned()
        .collect();
    Record { fields: keep }.emit(&[])
}

/// The retired ids alone, which a declaration composed again inherits.
pub fn retired_record(l: &Loaded) -> Vec<u8> {
    let keep: Vec<Field> = l
        .record
        .fields
        .iter()
        .filter(|f| f.name.as_slice() == b"retired")
        .cloned()
        .collect();
    Record { fields: keep }.emit(&[])
}

/// A generated id: the day the command was handed then five random lowercase letters or digits,
/// drawn until no record holds it and the declaration never retired it.
///
/// # Errors
///
/// The refusal's exit code, its line framed with the caller's label: no free id is found or the
/// store cannot be read.
pub fn mint(
    store: &Store,
    container: &[u8],
    l: &Loaded,
    today: &[u8],
    seed: u64,
    who: u32,
    label: &[u8],
) -> Result<Vec<u8>, i32> {
    let listing = keys(store, &cat(&[container, b"/"]), label)?;
    let mut held: Vec<Vec<u8>> = Vec::new();
    for k in &listing {
        held.push(lower(
            k.as_slice()
                .strip_prefix(&cat(&[container, b"/"])[..])
                .unwrap_or(k),
        ));
    }
    for _ in 0..50 {
        let id = compose_id(today, seed, who, draw());
        if !held.iter().any(|h| h == &lower(&id)) && !retired_has(l, &id) {
            return Ok(id);
        }
    }
    Err(fail(
        label,
        2,
        b"ERR_STORAGE_WRITE",
        &cat(&[
            b"no free id drawn for container '",
            container,
            b"' in 50 draws",
        ]),
    ))
}

/// The minting's counter, kept across calls in one process as today: every draw takes its next
/// value, a draw a taken id passes over included.
fn draw() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    N.fetch_add(1, Ordering::Relaxed)
}

/// A generated id: the day the command was handed, a hyphen, and the five characters the command's
/// seed, who is calling, and the minting's counter mix to. Pure: the mint hands the counter in.
fn compose_id(today: &[u8], seed: u64, who: u32, counter: u64) -> Vec<u8> {
    cat(&[today, b"-", &rand_five(seed, who, counter)])
}

/// The id's five random characters: the command's seed, who is calling, and the counter the
/// minting passes, mixed as the clock, the process id, and the counter were.
fn rand_five(seed: u64, who: u32, counter: u64) -> Vec<u8> {
    const C: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut bits = seed ^ (who as u64).rotate_left(17) ^ counter.rotate_left(33);
    let mut o = Vec::with_capacity(5);
    for _ in 0..5 {
        o.push(C[(bits % 36) as usize]);
        bits /= 36;
        if bits == 0 {
            bits = seed.rotate_left(7) | 1;
        }
    }
    o
}

/// What one job through the shared loop left, before the app's text: the core's answer and the
/// storage's notice after a success, the core's refusal, or the loop's own failure.
pub enum Ran {
    Answered {
        answer: Box<ctx_core::contract::Answer>,
        notice: Option<ctx_core::contract::Notice>,
    },
    Refused(ctx_core::contract::Refusal),
    Failed {
        rc: i32,
        err: Vec<u8>,
    },
}

/// One job through the pure core and the shared loop for the store namespace, under the command
/// line's policy: every address walked through its owner and the hooks told, though this family
/// names neither. No signal cleanup is armed, since today's store verbs never armed one.
pub fn job(inputs: &crate::inputs::Inputs, job: &ctx_core::job::Job) -> Ran {
    let store = Store::open(&inputs.root, NS);
    let bin = ctx_storage::drawer::engine_bin(&inputs.drawer);
    match ctx_loop::Loop::new(store, inputs.who, bin).run(job) {
        ctx_loop::Outcome::Answered {
            answer, landing, ..
        } => Ran::Answered {
            answer: Box::new(answer),
            notice: landing.notice,
        },
        ctx_loop::Outcome::Refused(r) => Ran::Refused(r),
        ctx_loop::Outcome::LandingRefused { refusal, .. } => Ran::Refused(refusal),
        ctx_loop::Outcome::TurnFailed(f) => {
            let label = job.function().name().to_vec();
            let msg = f.stderr.strip_prefix(b"unit: error: ").unwrap_or(&f.stderr);
            Ran::Failed {
                rc: f.rc,
                err: cat(&[&label, b": error: ", msg]),
            }
        }
        ctx_loop::Outcome::Unsupported(_) | ctx_loop::Outcome::Unanswered(_) => Ran::Failed {
            rc: 2,
            err: cat(&[
                job.function().name(),
                b": error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)\n",
            ]),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::compose_id;

    #[test]
    fn the_id_is_the_day_then_five_lowercase_characters_and_one_answer_twice() {
        let id = compose_id(b"2026-12-10", 1_796_889_668_621_048_500, 4321, 7);
        assert_eq!(
            id,
            compose_id(b"2026-12-10", 1_796_889_668_621_048_500, 4321, 7)
        );
        let text = String::from_utf8(id).unwrap();
        let tail = text.strip_prefix("2026-12-10-").unwrap();
        assert_eq!(tail.len(), 5);
        assert!(
            tail.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()),
            "{tail}"
        );
        // the counter is a source: the next draw differs, which is why one answer twice is read here
        assert_ne!(
            compose_id(b"2026-12-10", 1_796_889_668_621_048_500, 4321, 8),
            compose_id(b"2026-12-10", 1_796_889_668_621_048_500, 4321, 7)
        );
    }
}
