//! The containers container: a container declared as one record of the store's fixed
//! declaration schema, changed forward only, and dropped with every id it used retired. The
//! declaration's own verbs run through the pure core; this module keeps the installer's private
//! entries and the declaration's grammar check. The private reader (`ctx _store own | count |
//! drop`) is the same core decision through the shared loop as the store verbs; the installer's
//! in-process entries (`drop_owned`, `owned_live`, `live_lines`, `live_owner`, `count`,
//! `declaration`) keep the installer's own path.

use ctx_core::contract::Answer;
use ctx_core::job::{Caller, Job, StoreCount, StoreDrop, StoreOwn};
use ctx_core::record_write::declaration::DeclarationRecord;
use ctx_core::record_write::trace::{build_removal_record, removal_key};
use ctx_core::store_text::{containers_decl, retire_into, retired_line, Field, DROPPED_STATE};
use ctx_loop::run::{Loop, Outcome};
use ctx_record::refusal;
use ctx_record::store::Store;
use ctx_storage::fields::{self, Action, Decl};
use ctx_storage::flags;
use ctx_storage::records::{self, Record};

use super::wire::{self, Loaded, State};
use crate::stream::Output;

/// The removal reason an extension's uninstall writes on the fixed removal records of the data it
/// deletes: the uninstall itself, as the master's answer names it.
pub const UNINSTALL_DROP_REASON: &[u8] = b"the uninstall itself";

/// The fallback reason for a container drop that names none; the uninstall passes the uninstall
/// itself and the update's drop removes a container the new manifest no longer declares.
const INSTALLER_DROP_REASON: &[u8] = b"the extension installer";

/// The records and the declaration of a live container dropped together: every id retired,
/// the declaration kept with state dropped.
fn drop_live(
    store: &Store,
    name: &[u8],
    old: &Loaded,
    label: &[u8],
    sink: &mut Output,
) -> Result<(), i32> {
    let listing = wire::keys(store, &wire::cat(&[name, b"/"]), label, sink)?;
    let mut added = Vec::new();
    for k in &listing {
        let id = k
            .as_slice()
            .strip_prefix(&wire::cat(&[name, b"/"])[..])
            .unwrap_or(k);
        added.extend_from_slice(&retired_line(id));
    }
    let mut declaration = retire_into(&old.record, &added);
    declaration.extend_from_slice(DROPPED_STATE);
    let mut batch = Vec::new();
    for k in &listing {
        batch.extend_from_slice(&wire::cat(&[b"action=delete\nkey=", k, b"\n"]));
    }
    batch.extend_from_slice(&wire::cat(&[
        b"action=put\nkey=",
        wire::CONTAINERS,
        b"/",
        name,
        b"\nvalue_b64=",
        &records::b64(&declaration),
        b"\n",
    ]));
    store
        .batch(&batch)
        .map_err(|f| wire::frame(label, &f, sink))
}

/// The migrated `_decl/<name>` declaration drop: every record under the container removed with
/// its fixed removal record under `_trace/<name>/<id>/removed` so the id stays retired, and the
/// declaration record marked dropped with its version raised and its owner kept. The installer's
/// writes go untraced in this wave, so no declaration or record trace is written.
fn drop_migrated(
    store: &Store,
    name: &[u8],
    old: &Loaded,
    reason: &[u8],
    label: &[u8],
    sink: &mut Output,
) -> Result<(), i32> {
    let key = wire::cat(&[b"_decl/", name]);
    let raw = old.migrated.as_deref().unwrap_or_default();
    let dr = match DeclarationRecord::parse_at(b"store", &key, raw) {
        Ok(d) => d,
        Err(e) => return Err(wire::grammar(label, &e, sink)),
    };
    let now = ctx_storage::sys::universal_now();
    let prefix = wire::cat(&[name, b"/"]);
    let listing = wire::keys(store, &prefix, label, sink)?;
    let mut batch = Vec::new();
    for k in &listing {
        batch.extend_from_slice(&wire::cat(&[b"action=delete\nkey=", k, b"\n"]));
        let id = k
            .as_slice()
            .strip_prefix(&prefix[..])
            .unwrap_or(k.as_slice());
        let record_name = wire::cat(&[name, b"/", id]);
        let removal = removal_key(&record_name);
        let removed = build_removal_record(reason, &now);
        batch.extend_from_slice(&wire::cat(&[
            b"action=put\nkey=",
            &removal,
            b"\nvalue_b64=",
            &records::b64(&removed),
            b"\n",
        ]));
    }
    let old_ver = dr
        .mechanical
        .iter()
        .find(|f| f.name == b"_version")
        .and_then(|f| f.values.first())
        .and_then(|v| std::str::from_utf8(v).ok())
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|n| *n >= 1)
        .unwrap_or(1);
    let mut mechanical = Vec::new();
    if let Some(born) = dr.mechanical.iter().find(|f| f.name == b"_born") {
        mechanical.push(born.clone());
    }
    mechanical.push(Field::line(b"_changed", vec![now.clone()]));
    mechanical.push(Field::line(b"_change", vec![b"not_said".to_vec()]));
    mechanical.push(Field::line(
        b"_version",
        vec![old_ver.saturating_add(1).to_string().into_bytes()],
    ));
    let mut next = dr;
    next.state = Some(b"dropped".to_vec());
    next.mechanical = mechanical;
    let bytes = next.emit();
    if let Err(e) = DeclarationRecord::parse_at(b"store", &key, &bytes) {
        return Err(wire::grammar(label, &e, sink));
    }
    batch.extend_from_slice(&wire::cat(&[
        b"action=put\nkey=",
        &key,
        b"\nvalue_b64=",
        &records::b64(&bytes),
        b"\n",
    ]));
    store
        .record_batch(&batch)
        .map_err(|f| wire::frame(label, &f, sink))
}

/// The internal drop the uninstaller and the update call: a live declaration the named extension
/// owns is dropped like the user's delete, every record removed and every id retired. A dropped
/// or absent name is already done, so a settled or repeated run finishes. An uninstall's label
/// carries the uninstall itself as the reason; another caller takes the installer's reason.
///
/// # Errors
///
/// The refusal's exit code, its line printed: a live declaration another owner holds, its stored
/// declaration cannot be read, or a failed drop batch.
pub fn drop_owned(
    store: &Store,
    name: &[u8],
    owner: &[u8],
    label: &[u8],
    sink: &mut Output,
) -> Result<(), i32> {
    let reason: &[u8] = if label == b"extension-uninstall" {
        UNINSTALL_DROP_REASON
    } else {
        INSTALLER_DROP_REASON
    };
    drop_owned_with_reason(store, name, owner, reason, label, sink)
}

/// The internal drop with an explicit removal reason, the one the private `_store drop` entry
/// passes when the uninstaller answered delete.
///
/// # Errors
///
/// The refusal's exit code, its line printed: an empty reason, a live declaration another owner
/// holds, its stored declaration cannot be read, or a failed drop batch.
pub fn drop_owned_with_reason(
    store: &Store,
    name: &[u8],
    owner: &[u8],
    reason: &[u8],
    label: &[u8],
    sink: &mut Output,
) -> Result<(), i32> {
    if reason.is_empty() {
        return Err(wire::fail(
            label,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"a reason is required",
            sink,
        ));
    }
    let old = wire::decl_load(store, name, label, sink)?;
    match old.state {
        State::Absent | State::Dropped => return Ok(()),
        State::Live => {}
    }
    let held = old.record.value(b"owner");
    if held.as_slice() != owner {
        let who = if held.is_empty() {
            b"a workspace container".to_vec()
        } else {
            wire::cat(&[b"owned by extension '", &held, b"'"])
        };
        return Err(wire::fail(
            label,
            1,
            b"ERR_SCHEMA_VIOLATION",
            &wire::cat(&[
                b"container '",
                name,
                b"' is ",
                &who,
                b" (its owning extension answers for it)",
            ]),
            sink,
        ));
    }
    if old.migrated.is_some() {
        return drop_migrated(store, name, &old, reason, label, sink);
    }
    drop_live(store, name, &old, label, sink)
}

/// The live declarations one extension owns, in name order: the containers an uninstall
/// answers for beyond the install record's lines, read from both the migrated `_decl/<name>`
/// declaration records and the legacy `containers/<name>` lines, the migrated record winning
/// where both exist as the store reads them.
///
/// # Errors
///
/// The refusal's exit code, its line printed: the container listing cannot be read, or a stored
/// declaration is malformed.
pub fn owned_live(
    store: &Store,
    owner: &[u8],
    label: &[u8],
    sink: &mut Output,
) -> Result<Vec<Vec<u8>>, i32> {
    let legacy_prefix = wire::cat(&[wire::CONTAINERS, b"/"]);
    let keys = wire::keys(store, &legacy_prefix, label, sink)?;
    let mut names: Vec<Vec<u8>> = Vec::new();
    for k in keys {
        let name = k
            .as_slice()
            .strip_prefix(&legacy_prefix[..])
            .unwrap_or(k.as_slice())
            .to_vec();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    for (name, _) in wire::migrated_declarations(store, label, sink)? {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names.sort();
    let mut out = Vec::new();
    for name in names {
        let l = wire::decl_load(store, &name, label, sink)?;
        if l.state == State::Live && l.record.value(b"owner").as_slice() == owner {
            out.push(name);
        }
    }
    Ok(out)
}

/// A live declaration's content as the preview compares it: its description, minting, and
/// field lines, or None when the declaration is absent or dropped.
///
/// # Errors
///
/// The refusal's exit code, its line printed: the declaration cannot be read.
pub fn live_lines(
    store: &Store,
    name: &[u8],
    label: &[u8],
    sink: &mut Output,
) -> Result<Option<Vec<Vec<u8>>>, i32> {
    let l = wire::decl_load(store, name, label, sink)?;
    if l.state != State::Live {
        return Ok(None);
    }
    let names: [&[u8]; 3] = [&b"description"[..], &b"minting"[..], &b"fields"[..]];
    let mut out = Vec::new();
    for f in &l.record.fields {
        if names.contains(&f.name.as_slice()) {
            let one = Record {
                fields: vec![f.clone()],
            };
            for line in one.emit(&[]).split(|&c| c == b'\n') {
                if !line.is_empty() {
                    out.push(line.to_vec());
                }
            }
        }
    }
    Ok(Some(out))
}

/// Whether a name is live and owned by this extension, and its owner when owned.
///
/// # Errors
///
/// The refusal's exit code, its line printed: the declaration cannot be read.
pub fn live_owner(
    store: &Store,
    name: &[u8],
    label: &[u8],
    sink: &mut Output,
) -> Result<Option<Vec<u8>>, i32> {
    let l = wire::decl_load(store, name, label, sink)?;
    if l.state != State::Live {
        return Ok(None);
    }
    Ok(Some(l.record.value(b"owner")))
}

/// The declaration a '# container:' file holds, validated as `ctx store put containers/<name>`
/// validates its description, minting, and field lines: the record the store keeps, or the
/// refusal's message. Read at install and update only.
///
/// # Errors
///
/// The refusal's message bytes: a malformed line, a duplicate field, or a bad description or
/// minting.
pub fn declaration(bytes: &[u8]) -> Result<Vec<u8>, Vec<u8>> {
    let rec = records::parse(bytes).map_err(|e| refusal::store_text_body(&e.kind, e.line))?;
    let mut actions = Vec::new();
    for f in &rec.fields {
        match f.name.as_slice() {
            b"description" | b"minting" => {
                if f.values.len() != 1 {
                    return Err(wire::cat(&[
                        b"field '",
                        &f.name,
                        b"': one line (a container declaration holds one ",
                        &f.name,
                        b")",
                    ]));
                }
                actions.push(Action::Set(f.name.clone(), f.values[0].clone()));
            }
            b"fields" => {
                for v in &f.values {
                    actions.push(Action::Add(b"fields".to_vec(), v.clone()));
                }
            }
            other => {
                return Err(wire::cat(&[
                    b"field '",
                    other,
                    b"' is not declared (a container declaration holds description, minting, and fields)",
                ]))
            }
        }
    }
    let new = fields::apply(&containers_decl(), b"", &actions, b"")
        .map_err(|f| refusal::store_text_body(&f.kind, f.line))?;
    let core = records::parse(&new).map_err(|e| refusal::store_text_body(&e.kind, e.line))?;
    Decl::parse(&core.values(b"fields")).map_err(|r| refusal::store_text_body(&r.kind, r.line))?;
    Ok(new)
}

/// One private store reader job through the shared loop: the core decides, the loop takes the
/// store namespace's turn for a write, fetches and lands, and the one renderer makes the refusal
/// in today's `ctx _store` line. The loop's own lock line is framed under the same label, as
/// today's reader framed its own lock refusal.
fn run(inputs: &crate::inputs::Inputs, job: &Job) -> Result<Answer, (i32, Vec<u8>)> {
    let store = Store::open(&inputs.root, wire::NS);
    match Loop::door(store, inputs.who, ctx_storage::LOCK_WAIT).run(job) {
        Outcome::Answered { answer, .. } => Ok(answer),
        Outcome::Refused(r) | Outcome::LandingRefused { refusal: r, .. } => Err((
            refusal::exit_class(&r),
            refusal::line(&r, refusal::Form::Line),
        )),
        Outcome::TurnFailed(f) => Err((f.rc, wire::turn_line(b"ctx _store", &f))),
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => Err((
            2,
            b"ctx _store: error: the shared loop left no answer for this entry (ERR_CAPABILITY_UNSUPPORTED)\n"
                .to_vec(),
        )),
    }
}

/// The private reader's answer as today's exit code, an empty success silent.
fn silent(answer: Result<Answer, (i32, Vec<u8>)>, sink: &mut Output) -> i32 {
    match answer {
        Ok(_) => 0,
        Err((rc, line)) => {
            sink.err(&line);
            rc
        }
    }
}

/// The records a container holds, for the uninstall answer: the internal entry's count half.
///
/// # Errors
///
/// The refusal's exit code, its line printed: the container cannot be read.
pub fn count(store: &Store, name: &[u8], label: &[u8], sink: &mut Output) -> Result<usize, i32> {
    wire::keys(store, &wire::cat(&[name, b"/"]), label, sink).map(|k| k.len())
}

/// ctx _store own `<name>` `<owner>` `<declaration file>` | count `<name>`: the private entry the
/// installer writes a container's owner through, and the uninstaller counts its records with.
/// `own` answers the installer alone, known by the tag it sets for the call.
pub fn reader(
    drawer: &crate::listing::Drawer,
    args: &[std::ffi::OsString],
    sink: &mut Output,
) -> i32 {
    const LABEL: &[u8] = b"ctx _store";
    let inputs = crate::inputs::gather(&drawer.root, &drawer.dir);
    let a: Vec<Vec<u8>> = args.iter().map(|s| ctx_storage::sys::os_bytes(s)).collect();
    if a.first().map(Vec::as_slice) == Some(b"drop") {
        return reader_drop(&inputs, &a[1..], LABEL, sink);
    }
    match a.as_slice() {
        [verb, name, owner, file] if verb == b"own" => {
            let gate = ctx_storage::sys::env_bytes("CTX_EXTENSION_INSTALL");
            if gate.is_empty() {
                return wire::fail(
                    LABEL,
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    b"own answers the extension installer alone (CTX_EXTENSION_INSTALL names no extension)", sink);
            }
            if gate.as_slice() != owner.as_slice() {
                return wire::fail(
                    LABEL,
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &wire::cat(&[
                        b"own answers the extension installer alone (CTX_EXTENSION_INSTALL names '",
                        &gate,
                        b"', not the owner '",
                        owner,
                        b"')",
                    ]), sink);
            }
            if !ctx_storage::sys::is_file(file) {
                return wire::fail(
                    LABEL,
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &wire::cat(&[b"no container declaration at ", file]), sink);
            }
            if !wire::word_ok(name) {
                return wire::fail(
                    LABEL,
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &wire::cat(&[
                        b"malformed container name '",
                        &wire::escape(name),
                        b"' (letters, digits, underscore, and dash, starting with a letter or digit)",
                    ]), sink);
            }
            if name.as_slice() == wire::CONTAINERS {
                return wire::fail(
                    LABEL,
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    b"the container name 'containers' is the store's reserved name", sink);
            }
            let bytes = std::fs::read(ctx_storage::sys::path_of(file)).unwrap_or_default();
            let decl = match declaration(&bytes) {
                Ok(d) => d,
                Err(m) => return wire::fail(LABEL, 1, b"ERR_INVALID_ARGUMENT", &m, sink),
            };
            let job = Job::StoreOwn(StoreOwn {
                caller: Caller::default(),
                namespace: wire::NS.to_vec(),
                container: name.clone(),
                owner: owner.clone(),
                declaration: decl,
            });
            silent(run(&inputs, &job), sink)
        }
        [verb, name] if verb == b"count" => {
            let job = Job::StoreCount(StoreCount {
                caller: Caller::default(),
                namespace: wire::NS.to_vec(),
                container: name.clone(),
            });
            match run(&inputs, &job) {
                Ok(Answer::StoreCounted { count }) => {
                    wire::out(&wire::cat(&[count.to_string().as_bytes(), b"\n"]), sink);
                    0
                }
                Ok(_) => {
                    sink.err(
                        b"ctx _store: error: the shared loop answered an unexpected shape (ERR_CAPABILITY_UNSUPPORTED)\n",
                    );
                    2
                }
                Err((rc, line)) => {
                    sink.err(&line);
                    rc
                }
            }
        }
        _ => wire::fail(
            LABEL,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"usage: ctx _store own <name> <owner> <declaration file> | count <name> | drop <name> <owner> [--why=\"<reason>\"]", sink),
    }
}

/// The private `_store drop` entry: `<name> <owner>` with an optional `--why=<reason>`. The
/// uninstaller passes the uninstall itself; another installer drop takes the installer's reason
/// when none is given.
fn reader_drop(
    inputs: &crate::inputs::Inputs,
    rest: &[Vec<u8>],
    label: &[u8],
    sink: &mut Output,
) -> i32 {
    const USAGE: &[u8] = b"usage: ctx _store own <name> <owner> <declaration file> | count <name> | drop <name> <owner> [--why=\"<reason>\"]";
    let mut why: Option<&[u8]> = None;
    let mut words: Vec<&[u8]> = Vec::new();
    for token in rest {
        match flags::classify(token) {
            flags::Kind::Flag {
                name: b"why",
                value: Some(v),
            } => {
                if why.is_some() {
                    return wire::fail(
                        label,
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        &wire::cat(&[b"--why is given twice (", USAGE, b")"]),
                        sink,
                    );
                }
                why = Some(v);
            }
            flags::Kind::Word(w) => words.push(w),
            _ => {
                return wire::fail(label, 1, b"ERR_INVALID_ARGUMENT", USAGE, sink);
            }
        }
    }
    if words.len() != 2 {
        return wire::fail(label, 1, b"ERR_INVALID_ARGUMENT", USAGE, sink);
    }
    let name = words[0];
    let owner = words[1];
    if let Some(v) = why {
        if v.is_empty() {
            return wire::fail(
                label,
                1,
                b"ERR_INVALID_ARGUMENT",
                b"a reason is required (--why=\"<reason>\")",
                sink,
            );
        }
        if v.contains(&b'\n') || v.contains(&b'\r') {
            return wire::fail(
                label,
                1,
                b"ERR_INVALID_ARGUMENT",
                b"a reason is one line (no newline)",
                sink,
            );
        }
    }
    let gate = ctx_storage::sys::env_bytes("CTX_EXTENSION_INSTALL");
    if gate.is_empty() {
        return wire::fail(
            label,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"drop answers the extension uninstaller alone (CTX_EXTENSION_INSTALL names no extension)",
            sink,
        );
    }
    if gate.as_slice() != owner {
        return wire::fail(
            label,
            1,
            b"ERR_INVALID_ARGUMENT",
            &wire::cat(&[
                b"drop answers the extension uninstaller alone (CTX_EXTENSION_INSTALL names '",
                &gate,
                b"', not the owner '",
                owner,
                b"')",
            ]),
            sink,
        );
    }
    let reason: &[u8] = why.unwrap_or(INSTALLER_DROP_REASON);
    let store = Store::open(&inputs.root, wire::NS);
    let migrated_key = wire::cat(&[b"_decl/", name]);
    match store.record_get(&migrated_key) {
        Ok(Some(_)) => match drop_owned_with_reason(&store, name, owner, reason, label, sink) {
            Ok(()) => 0,
            Err(rc) => rc,
        },
        Ok(None) => {
            let job = Job::StoreDrop(StoreDrop {
                caller: Caller::default(),
                namespace: wire::NS.to_vec(),
                container: name.to_vec(),
                owner: owner.to_vec(),
                reason: reason.to_vec(),
            });
            silent(run(inputs, &job), sink)
        }
        Err(f) => wire::frame(label, &f, sink),
    }
}
