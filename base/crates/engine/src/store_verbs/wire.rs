//! The wire the store verbs share: the one namespace, the container declaration read into its
//! typed fields, the record grammar's writes checked against it, and the refusal lines.

use ctx_record::store::{Fail, Store};
use ctx_storage::fields::{self, Decl};
use ctx_storage::records::{self, Record};

use crate::stream::Output;

pub const NS: &[u8] = b"store";

pub const CONTAINERS: &[u8] = b"containers";

pub fn out(b: &[u8], sink: &mut Output) {
    sink.out(b);
}

pub fn line(b: &[u8], sink: &mut Output) {
    sink.err(&[b, b"\n"].concat());
}

pub fn cat(parts: &[&[u8]]) -> Vec<u8> {
    let mut v = Vec::new();
    for p in parts {
        v.extend_from_slice(p);
    }
    v
}

/// `<label>: error: <message> (<code>)`, rc 1 or 2.
pub fn fail(label: &[u8], rc: i32, code: &[u8], message: &[u8], sink: &mut Output) -> i32 {
    line(&crate::refuse::body(label, Some(code), message), sink);
    rc
}

/// A library refusal re-framed under the verb's name: its `<function>: error: ` prefix
/// dropped, its code kept.
pub fn frame(label: &[u8], f: &Fail, sink: &mut Output) -> i32 {
    let first = f.stderr.split(|&c| c == b'\n').next().unwrap_or_default();
    let msg = match first.windows(9).position(|w| w == b": error: ") {
        Some(p) => &first[p + 9..],
        None => first,
    };
    line(&cat(&[label, b": error: ", msg]), sink);
    f.rc
}

/// The loop's own turn line under a caller's label: its `lib.lock: error: ` or `unit: error: `
/// prefix dropped, the code kept, as today's verbs framed their lock failure.
pub fn turn_line(label: &[u8], f: &Fail) -> Vec<u8> {
    let msg = f
        .stderr
        .strip_prefix(b"lib.lock: error: ")
        .or_else(|| f.stderr.strip_prefix(b"unit: error: "))
        .unwrap_or(&f.stderr);
    cat(&[label, b": error: ", msg])
}

/// The store grammar's refusal under the verb's label: the one renderer makes the sentence, the
/// grammar's own code chooses the exit class.
pub fn grammar(label: &[u8], e: &ctx_core::store_text::StoreTextError, sink: &mut Output) -> i32 {
    fail(
        label,
        1,
        e.code.as_bytes(),
        &ctx_record::refusal::store_text_body(&e.kind, e.line),
        sink,
    )
}

/// The verb's scratch-write refusal the shell printed when it could not stage a value.
pub fn scratch(label: &[u8], rc: i32, code: &[u8], message: &[u8], sink: &mut Output) -> i32 {
    fail(label, rc, code, message, sink)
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
    pub field_lines: Vec<Vec<u8>>,
}

/// One key's value, or None when it is absent.
///
/// # Errors
///
/// The refusal's exit code, its line framed with the caller's label: the store cannot be read.
pub fn fetch(
    store: &Store,
    key: &[u8],
    label: &[u8],
    sink: &mut Output,
) -> Result<Option<Vec<u8>>, i32> {
    match store.get(key) {
        Ok(v) => Ok(v),
        Err(f) => Err(frame(label, &f, sink)),
    }
}

/// The keys under a prefix, in the driver's order.
///
/// # Errors
///
/// The refusal's exit code, its line framed with the caller's label: the store cannot be read.
pub fn keys(
    store: &Store,
    prefix: &[u8],
    label: &[u8],
    sink: &mut Output,
) -> Result<Vec<Vec<u8>>, i32> {
    match store.list_checked(prefix) {
        Ok(v) => Ok(v),
        Err(f) => Err(frame(label, &f, sink)),
    }
}

/// The package layer's old direct-write path until its sink lane.
pub fn keys_direct(store: &Store, prefix: &[u8], label: &[u8]) -> Result<Vec<Vec<u8>>, i32> {
    let mut sink = Output::live();
    keys(store, prefix, label, &mut sink)
}

/// The package layer's old direct-write path until its sink lane.
pub fn frame_direct(label: &[u8], f: &Fail) -> i32 {
    let mut sink = Output::live();
    frame(label, f, &mut sink)
}

/// The declaration of `name`, its state, and its field lines.
///
/// # Errors
///
/// The refusal's exit code, its line framed with the caller's label: the stored declaration
/// cannot be read or is malformed. An undeclared container is Ok with the Absent state.
pub fn decl_load(
    store: &Store,
    name: &[u8],
    label: &[u8],
    sink: &mut Output,
) -> Result<Loaded, i32> {
    let Some(raw) = fetch(store, &cat(&[CONTAINERS, b"/", name]), label, sink)? else {
        return Ok(Loaded {
            state: State::Absent,
            record: Record::default(),
            field_lines: Vec::new(),
        });
    };
    let rec = match records::parse(&raw) {
        Ok(r) => r,
        Err(e) => {
            return Err(grammar(label, &e, sink));
        }
    };
    let field_lines = rec.values(b"fields");
    let state = if rec.value(b"state") == b"dropped" {
        State::Dropped
    } else {
        State::Live
    };
    Ok(Loaded {
        state,
        record: rec,
        field_lines,
    })
}

/// The declaration the container's field lines name.
///
/// # Errors
///
/// The refusal's exit code, its line framed with the caller's label: a field line is malformed.
pub fn decl_of(l: &Loaded, label: &[u8], sink: &mut Output) -> Result<Decl, i32> {
    match Decl::parse(&l.field_lines) {
        Ok(d) => Ok(d),
        Err(r) => Err(grammar(label, &r, sink)),
    }
}

/// The record's write forms with its declared fields applied.
///
/// # Errors
///
/// The refusal's exit code, its line framed with the caller's label: a field is missing, unknown,
/// or breaks its declared name.
pub fn effective(l: &Loaded, rec: &[u8], label: &[u8], sink: &mut Output) -> Result<Vec<u8>, i32> {
    let d = decl_of(l, label, sink)?;
    fields::effective(&d, rec).map_err(|f| grammar(label, &f, sink))
}

/// The declared list fields and the built in ref, blank separated outputs aside: the core's one
/// scan, shared with the private doorway.
pub fn list_names(l: &Loaded) -> Vec<Vec<u8>> {
    ctx_core::store_text::list_names(&l.field_lines)
}

/// The app's counter base for one generated id: a block of the minting's 50 draws reserved, so a
/// later mint in the same process never starts in an earlier call's window. The counter is the
/// app's process state today; the core draws from the value handed in and keeps none.
pub fn next_counter() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    N.fetch_add(50, Ordering::Relaxed)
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
            let label = ctx_record::refusal::function_label(job.function());
            Ran::Failed {
                rc: f.rc,
                err: turn_line(&label, &f),
            }
        }
        ctx_loop::Outcome::Unsupported(_) | ctx_loop::Outcome::Unanswered(_) => Ran::Failed {
            rc: 2,
            err: cat(&[
                &ctx_record::refusal::function_label(job.function()),
                b": error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)\n",
            ]),
        },
    }
}
