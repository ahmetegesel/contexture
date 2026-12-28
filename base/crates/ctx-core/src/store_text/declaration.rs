//! The store declaration's stored text: the containers container's fixed declaration and the
//! composition of a declaration from the lines the store keeps (retired ids, owner, state). The
//! grammar lives in `fields` and `record`; this module writes only the bytes a declaration keeps.

use super::fields::{Decl, FieldDecl, RemovalRule};
use super::record::{Field, Record};
use crate::text::q_join;

/// The declarations container's name.
pub const CONTAINERS: &[u8] = b"containers";

/// The dropped state's line, appended after a dropped declaration's ids.
pub const DROPPED_STATE: &[u8] = b"state: \"dropped\"\n";

/// The containers container's declaration as the typed declaration the write forms check.
pub fn containers_decl() -> Decl {
    Decl {
        container: Vec::new(),
        fields: vec![
            FieldDecl {
                name: b"description".to_vec(),
                required: true,
                block: false,
                list: false,
                oneof: None,
                default: None,
                never: false,
            },
            FieldDecl {
                name: b"minting".to_vec(),
                required: true,
                block: false,
                list: false,
                oneof: Some((
                    vec![b"given".to_vec(), b"generated".to_vec()],
                    b"given|generated".to_vec(),
                )),
                default: None,
                never: false,
            },
            FieldDecl {
                name: b"fields".to_vec(),
                required: false,
                block: false,
                list: true,
                oneof: None,
                default: None,
                never: false,
            },
        ],
        moves: Vec::new(),
        removal: RemovalRule::Retired,
    }
}

/// One retired id's stored line, as the store writes it beside the declaration it keeps.
pub fn retired_line(id: &[u8]) -> Vec<u8> {
    q_join(&[b"retired: \"", id, b"\"\n"])
}

/// One owner's stored line, as the installer writes it on a declaration it declares.
pub fn owner_line(owner: &[u8]) -> Vec<u8> {
    q_join(&[b"owner: \"", &super::record::esc(owner), b"\"\n"])
}

fn put(out: &mut Vec<u8>, f: &Field) {
    let one = Record {
        fields: vec![f.clone()],
    };
    out.extend_from_slice(&one.emit(&[]));
}

/// The declaration with the store kept lines placed after description minting fields.
pub fn compose(new: &[u8], kept: &[u8]) -> Vec<u8> {
    let Ok(rec) = super::record::parse(new) else {
        return new.to_vec();
    };
    let names: [&[u8]; 3] = [b"description", b"minting", b"fields"];
    let mut out = Vec::new();
    let mut done = false;
    for f in &rec.fields {
        if !done && !names.contains(&f.name.as_slice()) {
            out.extend_from_slice(kept);
            done = true;
        }
        put(&mut out, f);
    }
    if !done {
        out.extend_from_slice(kept);
    }
    out
}

/// The stored declaration's retired ids, owner, and state kept when it changes.
pub fn system_record(rec: &Record) -> Vec<u8> {
    let keep: Vec<Field> = rec
        .fields
        .iter()
        .filter(|f| matches!(f.name.as_slice(), b"retired" | b"state" | b"owner"))
        .cloned()
        .collect();
    Record { fields: keep }.emit(&[])
}

/// The retired ids alone, which a declaration composed again inherits.
pub fn retired_record(rec: &Record) -> Vec<u8> {
    let keep: Vec<Field> = rec
        .fields
        .iter()
        .filter(|f| f.name.as_slice() == b"retired")
        .cloned()
        .collect();
    Record { fields: keep }.emit(&[])
}

/// The declaration with the lines added after the ids it already retired, its owner kept beside
/// them, and its state last.
pub fn retire_into(rec: &Record, added: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut retired = Vec::new();
    let mut owner = Vec::new();
    let mut state = Vec::new();
    for f in &rec.fields {
        match f.name.as_slice() {
            b"retired" => retired.push(f.clone()),
            b"owner" => owner.push(f.clone()),
            b"state" => state.push(f.clone()),
            _ => put(&mut out, f),
        }
    }
    out.extend_from_slice(&Record { fields: retired }.emit(&[]));
    out.extend_from_slice(added);
    out.extend_from_slice(&Record { fields: owner }.emit(&[]));
    out.extend_from_slice(&Record { fields: state }.emit(&[]));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_composed_declaration_keeps_the_retired_ids_after_its_fields() {
        let new =
            b"description: \"fresh\"\nminting: \"generated\"\nfields: \"body: optional line\"\n";
        let kept = b"retired: \"b\"\nretired: \"a\"\n";
        assert_eq!(
            compose(new, kept),
            b"description: \"fresh\"\nminting: \"generated\"\nfields: \"body: optional line\"\nretired: \"b\"\nretired: \"a\"\n"
        );
    }

    #[test]
    fn a_retired_id_lands_after_the_old_ones_and_the_dropped_state_last() {
        let rec = super::super::record::parse(
            b"description: \"items\"\nminting: \"given\"\nfields: \"what: required line\"\nretired: \"a\"\n",
        )
        .unwrap();
        let mut added = retired_line(b"b");
        added.extend_from_slice(&retired_line(b"c"));
        let old = retire_into(&rec, &added);
        assert_eq!(
            old,
            b"description: \"items\"\nminting: \"given\"\nfields: \"what: required line\"\nretired: \"a\"\nretired: \"b\"\nretired: \"c\"\n"
        );
        let mut dropped = old;
        dropped.extend_from_slice(DROPPED_STATE);
        assert!(dropped.ends_with(b"retired: \"c\"\nstate: \"dropped\"\n"));
    }
}
