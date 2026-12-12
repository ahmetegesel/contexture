//! The containers container: a container declared as one record of the store's fixed
//! declaration schema, changed forward only, and dropped with every id it used retired. The
//! declaration's own verbs run through the pure core; this module keeps the installer's private
//! entries and the declaration's grammar check.

use ctx_core::store_text::{
    compose, containers_decl, owner_line, retire_into, retired_line, retired_record, system_record,
    DROPPED_STATE,
};
use ctx_record::store::Store;
use ctx_storage::fields::{self, Action, Decl};
use ctx_storage::records::{self, Record};

use super::wire::{self, Loaded, State};

/// The records and the declaration of a live container dropped together: every id retired,
/// the declaration kept with state dropped.
fn drop_live(store: &Store, name: &[u8], old: &Loaded, label: &[u8]) -> Result<(), i32> {
    let listing = wire::keys(store, &wire::cat(&[name, b"/"]), label)?;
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
    store.batch(&batch).map_err(|f| wire::frame(label, &f))
}

/// The internal drop the uninstaller calls: a live declaration the named extension owns is
/// dropped like the user's delete, every record removed and every id retired. A dropped or
/// absent name is already done, so a settled or repeated run finishes.
///
/// # Errors
///
/// The refusal's exit code, its line printed: a live declaration another owner holds, its stored
/// declaration cannot be read, or a failed drop batch.
pub fn drop_owned(store: &Store, name: &[u8], owner: &[u8], label: &[u8]) -> Result<(), i32> {
    let old = wire::decl_load(store, name, label)?;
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
        ));
    }
    drop_live(store, name, &old, label)
}

/// The live declarations one extension owns, in name order: the containers an uninstall
/// answers for beyond the install record's lines.
///
/// # Errors
///
/// The refusal's exit code, its line printed: the container listing cannot be read.
pub fn owned_live(store: &Store, owner: &[u8], label: &[u8]) -> Result<Vec<Vec<u8>>, i32> {
    let keys = wire::keys(store, &wire::cat(&[wire::CONTAINERS, b"/"]), label)?;
    let mut out = Vec::new();
    for k in keys {
        let name = k
            .as_slice()
            .strip_prefix(&wire::cat(&[wire::CONTAINERS, b"/"])[..])
            .unwrap_or(k.as_slice());
        let l = wire::decl_load(store, name, label)?;
        if l.state == State::Live && l.record.value(b"owner").as_slice() == owner {
            out.push(name.to_vec());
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
pub fn live_lines(store: &Store, name: &[u8], label: &[u8]) -> Result<Option<Vec<Vec<u8>>>, i32> {
    let l = wire::decl_load(store, name, label)?;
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
pub fn live_owner(store: &Store, name: &[u8], label: &[u8]) -> Result<Option<Vec<u8>>, i32> {
    let l = wire::decl_load(store, name, label)?;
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
    let rec =
        records::parse(bytes).map_err(|e| ctx_record::refusal::store_text_body(&e.kind, e.line))?;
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
        .map_err(|f| ctx_record::refusal::store_text_body(&f.kind, f.line))?;
    let core =
        records::parse(&new).map_err(|e| ctx_record::refusal::store_text_body(&e.kind, e.line))?;
    Decl::parse(&core.values(b"fields"))
        .map_err(|r| ctx_record::refusal::store_text_body(&r.kind, r.line))?;
    Ok(new)
}

/// The internal entry the installer calls: declare a container under its owning extension, or
/// change the declaration of a live one the same extension owns. A live declaration another
/// extension (or no extension) holds refuses; a dropped name is free and keeps its retired ids.
///
/// # Errors
///
/// The refusal's exit code, its line printed: a malformed or reserved name, the name is owned
/// elsewhere, the declaration changed shape, or the write fails.
pub fn own(store: &Store, name: &[u8], owner: &[u8], decl: &[u8], label: &[u8]) -> Result<(), i32> {
    if !wire::word_ok(name) {
        return Err(wire::fail(
            label,
            1,
            b"ERR_INVALID_ARGUMENT",
            &wire::cat(&[
                b"malformed container name '",
                &wire::escape(name),
                b"' (letters, digits, underscore, and dash, starting with a letter or digit)",
            ]),
        ));
    }
    if name == wire::CONTAINERS {
        return Err(wire::fail(
            label,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"the container name 'containers' is the store's reserved name",
        ));
    }
    let old = wire::decl_load(store, name, label)?;
    let composed = if old.state == State::Live {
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
                    b" (choose another name: --as=container:",
                    name,
                    b"=<alias>)",
                ]),
            ));
        }
        compose(decl, &system_record(&old.record))
    } else {
        let mut kept = retired_record(&old.record);
        kept.extend_from_slice(&owner_line(owner));
        compose(decl, &kept)
    };
    store
        .put(&wire::cat(&[wire::CONTAINERS, b"/", name]), &composed)
        .map_err(|f| wire::frame(label, &f))
}

/// The records a container holds, for the uninstall answer: the internal entry's count half.
///
/// # Errors
///
/// The refusal's exit code, its line printed: the container cannot be read.
pub fn count(store: &Store, name: &[u8], label: &[u8]) -> Result<usize, i32> {
    wire::keys(store, &wire::cat(&[name, b"/"]), label).map(|k| k.len())
}

/// ctx _store own `<name>` `<owner>` `<declaration file>` | count `<name>`: the private entry the
/// installer writes a container's owner through, and the uninstaller counts its records with.
/// `own` answers the installer alone, known by the tag it sets for the call.
pub fn reader(drawer: &crate::listing::Drawer, args: &[std::ffi::OsString]) -> i32 {
    const LABEL: &[u8] = b"ctx _store";
    let inputs = crate::inputs::gather(&drawer.root, &drawer.dir);
    let a: Vec<Vec<u8>> = args.iter().map(|s| ctx_storage::sys::os_bytes(s)).collect();
    match a.as_slice() {
        [verb, name, owner, file] if verb == b"own" => {
            let gate = ctx_storage::sys::env_bytes("CTX_EXTENSION_INSTALL");
            if gate.is_empty() {
                return wire::fail(
                    LABEL,
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    b"own answers the extension installer alone (CTX_EXTENSION_INSTALL names no extension)",
                );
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
                    ]),
                );
            }
            if !ctx_storage::sys::is_file(file) {
                return wire::fail(
                    LABEL,
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &wire::cat(&[b"no container declaration at ", file]),
                );
            }
            let bytes = std::fs::read(ctx_storage::sys::path_of(file)).unwrap_or_default();
            let decl = match declaration(&bytes) {
                Ok(d) => d,
                Err(m) => return wire::fail(LABEL, 1, b"ERR_INVALID_ARGUMENT", &m),
            };
            let store = Store::open(&inputs.root, wire::NS);
            let _lock = match store.lock(inputs.who) {
                Ok(l) => l,
                Err(f) => return wire::frame(LABEL, &f),
            };
            match own(&store, name, owner, &decl, LABEL) {
                Ok(()) => 0,
                Err(rc) => rc,
            }
        }
        [verb, name] if verb == b"count" => {
            let store = Store::open(&inputs.root, wire::NS);
            match count(&store, name, LABEL) {
                Ok(n) => {
                    wire::out(&wire::cat(&[n.to_string().as_bytes(), b"\n"]));
                    0
                }
                Err(rc) => rc,
            }
        }
        [verb, name, owner] if verb == b"drop" => {
            let gate = ctx_storage::sys::env_bytes("CTX_EXTENSION_INSTALL");
            if gate.is_empty() {
                return wire::fail(
                    LABEL,
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    b"drop answers the extension uninstaller alone (CTX_EXTENSION_INSTALL names no extension)",
                );
            }
            if gate.as_slice() != owner.as_slice() {
                return wire::fail(
                    LABEL,
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    &wire::cat(&[
                        b"drop answers the extension uninstaller alone (CTX_EXTENSION_INSTALL names '",
                        &gate,
                        b"', not the owner '",
                        owner,
                        b"')",
                    ]),
                );
            }
            let store = Store::open(&inputs.root, wire::NS);
            let _lock = match store.lock(inputs.who) {
                Ok(l) => l,
                Err(f) => return wire::frame(LABEL, &f),
            };
            match drop_owned(&store, name, owner, LABEL) {
                Ok(()) => 0,
                Err(rc) => rc,
            }
        }
        _ => wire::fail(
            LABEL,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"usage: ctx _store own <name> <owner> <declaration file> | count <name> | drop <name> <owner>",
        ),
    }
}
