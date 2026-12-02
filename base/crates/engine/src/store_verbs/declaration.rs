//! The containers container: a container declared as one record of the store's fixed
//! declaration schema, changed forward only, and dropped with every id it used retired.

use ctx_record::store::Store;
use ctx_storage::fields::{self, Action, Decl};
use ctx_storage::records::{self, Record};

use super::wire::{self, Loaded, State};

fn containers_decl() -> Decl {
    Decl::parse(super::wire::CONTAINERS_DECL).unwrap_or_default()
}

fn refuse_system(name: &[u8], actions: &[Action], label: &[u8]) -> Result<(), i32> {
    for a in actions {
        let f = match a {
            Action::Set(f, _)
            | Action::Add(f, _)
            | Action::Remove(f, _)
            | Action::Unset(f)
            | Action::Block(f, _) => f,
        };
        if f.as_slice() == name {
            return Err(wire::fail(
                label,
                1,
                b"ERR_SCHEMA_VIOLATION",
                &wire::cat(&[b"field '", name, b"' is not declared (the store keeps it)"]),
            ));
        }
    }
    Ok(())
}

/// The declaration with the store kept lines placed after description minting fields.
fn compose(new: &[u8], kept: &[u8]) -> Vec<u8> {
    let Ok(rec) = records::parse(new) else {
        return new.to_vec();
    };
    let names: [&[u8]; 3] = [&b"description"[..], &b"minting"[..], &b"fields"[..]];
    let mut out = Vec::new();
    let mut done = false;
    for f in &rec.fields {
        if !done && !names.iter().any(|n| *n == f.name.as_slice()) {
            out.extend_from_slice(kept);
            done = true;
        }
        let one = Record {
            fields: vec![f.clone()],
        };
        out.extend_from_slice(&one.emit(&[]));
    }
    if !done {
        out.extend_from_slice(kept);
    }
    out
}

fn check_fields(new: &[u8], label: &[u8]) -> Result<(), i32> {
    let Ok(rec) = records::parse(new) else {
        return Err(wire::fail(
            label,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"cannot read the declaration whole",
        ));
    };
    let lines = rec.values(b"fields");
    match Decl::parse(&lines) {
        Ok(_) => Ok(()),
        Err(r) => Err(wire::fail(label, 1, b"ERR_INVALID_ARGUMENT", &r.message)),
    }
}

/// put containers/<name>: declare a container, inheriting the retired ids of a dropped name.
pub fn declare(
    store: &Store,
    name: &[u8],
    actions: &[Action],
    label: &[u8],
) -> Result<Vec<u8>, i32> {
    let old = wire::decl_load(store, name, label)?;
    if old.state == State::Live {
        return Err(wire::fail(
            label,
            1,
            b"ERR_ENTITY_EXISTS",
            &wire::cat(&[
                b"container '",
                name,
                b"' is already declared (set containers/",
                name,
                b" changes it)",
            ]),
        ));
    }
    refuse_system(b"retired", actions, label)?;
    refuse_system(b"state", actions, label)?;
    let new = match fields::apply(&containers_decl(), b"", actions, &wire::today()) {
        Ok(v) => v,
        Err(f) => return Err(wire::fail(label, 1, f.code.as_bytes(), &f.message)),
    };
    check_fields(&new, label)?;
    let kept = wire::retired_record(&old);
    let composed = compose(&new, &kept);
    if let Err(f) = store.put(&wire::cat(&[wire::CONTAINERS, b"/", name]), &composed) {
        return Err(wire::frame(label, &f));
    }
    Ok(name.to_vec())
}

/// set containers/<name>: change a declaration forward only, its retired ids and state kept.
pub fn change(
    store: &Store,
    name: &[u8],
    actions: &[Action],
    label: &[u8],
) -> Result<Vec<u8>, i32> {
    let old = wire::decl_load(store, name, label)?;
    match old.state {
        State::Absent => {
            return Err(wire::fail(
                label,
                1,
                b"ERR_ENTITY_NOT_FOUND",
                &wire::cat(&[b"container '", name, b"' is not declared"]),
            ))
        }
        State::Dropped => {
            return Err(wire::fail(
                label,
                1,
                b"ERR_ENTITY_NOT_FOUND",
                &wire::cat(&[
                    b"container '",
                    name,
                    b"' is dropped (put containers/",
                    name,
                    b" declares it again)",
                ]),
            ))
        }
        State::Live => {}
    }
    refuse_system(b"retired", actions, label)?;
    refuse_system(b"state", actions, label)?;
    let core: Vec<records::Field> = old
        .record
        .fields
        .iter()
        .filter(|f| !matches!(f.name.as_slice(), b"retired" | b"state"))
        .cloned()
        .collect();
    let old_core = Record { fields: core }.emit(&[]);
    let new = match fields::apply(&containers_decl(), &old_core, actions, &wire::today()) {
        Ok(v) => v,
        Err(f) => return Err(wire::fail(label, 1, f.code.as_bytes(), &f.message)),
    };
    check_fields(&new, label)?;
    let composed = compose(&new, &wire::system_record(&old));
    if let Err(f) = store.put(&wire::cat(&[wire::CONTAINERS, b"/", name]), &composed) {
        return Err(wire::frame(label, &f));
    }
    Ok(name.to_vec())
}

/// delete containers/<name>: every record removed and the declaration kept dropped, every id
/// it used retired, in one batch.
pub fn drop_container(store: &Store, name: &[u8], label: &[u8]) -> Result<Vec<u8>, i32> {
    let old = wire::decl_load(store, name, label)?;
    match old.state {
        State::Absent => {
            return Err(wire::fail(
                label,
                1,
                b"ERR_ENTITY_NOT_FOUND",
                &wire::cat(&[b"container '", name, b"' is not declared"]),
            ))
        }
        State::Dropped => {
            return Err(wire::fail(
                label,
                1,
                b"ERR_ENTITY_NOT_FOUND",
                &wire::cat(&[b"container '", name, b"' is already dropped"]),
            ))
        }
        State::Live => {}
    }
    let listing = wire::keys(store, &wire::cat(&[name, b"/"]), label)?;
    let mut added = Vec::new();
    for k in &listing {
        let id = k
            .as_slice()
            .strip_prefix(&wire::cat(&[name, b"/"])[..])
            .unwrap_or(k);
        added.extend_from_slice(&wire::cat(&[b"retired: \"", id, b"\"\n"]));
    }
    let mut declaration = wire::retire_into(&old, &added);
    declaration.extend_from_slice(b"state: \"dropped\"\n");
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
    if let Err(f) = store.batch(&batch) {
        return Err(wire::frame(label, &f));
    }
    Ok(name.to_vec())
}

/// The declaration kept beside a record's deletion: the record's id retired.
pub fn retire_record(store: &Store, container: &[u8], id: &[u8], label: &[u8]) -> Result<(), i32> {
    let old: Loaded = wire::decl_load(store, container, label)?;
    let mut added = Vec::new();
    added.extend_from_slice(&wire::cat(&[b"retired: \"", id, b"\"\n"]));
    let declaration = wire::retire_into(&old, &added);
    let mut batch = Vec::new();
    batch.extend_from_slice(&wire::cat(&[
        b"action=delete\nkey=",
        container,
        b"/",
        id,
        b"\n",
    ]));
    batch.extend_from_slice(&wire::cat(&[
        b"action=put\nkey=",
        wire::CONTAINERS,
        b"/",
        container,
        b"\nvalue_b64=",
        &records::b64(&declaration),
        b"\n",
    ]));
    store.batch(&batch).map_err(|f| wire::frame(label, &f))
}
