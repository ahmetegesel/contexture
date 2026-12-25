//! Declarations as records called directly: the declaration record's shape and grammar, its
//! canonical emitted bytes, its key layouts, its mechanical fields, uniqueness per parent, the
//! store read alias, and its trace key. Pure: no storage, file, process, or clock.

#![cfg(test)]

use ctx_core::contract::ERR_ENTITY_EXISTS;
use ctx_core::record_write::declaration::{
    check_unique_per_parent, declaration_key, declaration_read_key, declaration_trace_key,
    parse_declaration_key, store_alias_key, DeclarationRecord, DECL_AREA, TRACE_AREA,
};
use ctx_core::store_rule::key::ReservedArea;
use ctx_core::store_text::{StoreTextKind, ERR_SCHEMA_VIOLATION};

const IDEA_DECL: &[u8] = b"module: \"ideas\"
parent: \"\"
name: \"idea\"
description: \"one idea in the dump, kept until a unit picks it up or the human drops it\"
minting: \"given\"
fields: \"what: required block\"
fields: \"why: optional block\"
fields: \"status: optional line one-of OPEN|PICKED|DROPPED default OPEN\"
fields: \"dumped: optional line default today never\"
fields: \"picked_by: optional line\"
fields: \"reason: optional line\"
fields: \"note: optional block\"
moves: \"add from none to OPEN needs what\"
moves: \"pick from OPEN to PICKED needs picked_by\"
moves: \"drop from OPEN to DROPPED needs reason\"
moves: \"reopen from PICKED|DROPPED to OPEN needs how, why\"
remove: \"never\"
_born: \"2026-12-20T08:00:00.000000Z\"
_changed: \"2026-12-20T08:00:00.000000Z\"
_change: \"not_said\"
_version: \"1\"
";

fn parse(bytes: &[u8]) -> DeclarationRecord {
    DeclarationRecord::parse(bytes).expect("declaration record")
}

#[test]
fn declaration_record_round_trips_its_pinned_bytes_and_grammar() {
    let rec = parse(IDEA_DECL);
    assert_eq!(rec.module, b"ideas");
    assert_eq!(rec.parent, b"");
    assert_eq!(rec.name, b"idea");
    assert_eq!(rec.minting, b"given");
    assert_eq!(rec.fields.len(), 7);
    assert_eq!(rec.moves.len(), 4);
    assert_eq!(rec.remove.as_deref(), Some(&b"never"[..]));
    assert_eq!(rec.emit(), IDEA_DECL);
    let decl = rec.decl().expect("declaration");
    assert!(decl.field(b"dumped").expect("dumped").never);
    assert!(!decl.field(b"status").expect("status").never);
    assert!(decl.remove_never);
    assert_eq!(decl.moves.len(), 4);
    assert_eq!(decl.moves[0].name, b"add");
    assert!(decl.moves[0].create);
    assert_eq!(
        decl.moves[3].from,
        vec![b"PICKED".to_vec(), b"DROPPED".to_vec()]
    );
    assert_eq!(decl.moves[3].to, vec![b"OPEN".to_vec()]);
    assert_eq!(decl.moves[3].needs, vec![b"how".to_vec(), b"why".to_vec()]);
    assert_eq!(rec.key().expect("key"), b"_decl/idea");
    assert_eq!(rec.trace_key(3).expect("trace key"), b"_trace/_decl/idea/3");
}

#[test]
fn declaration_keys_layout_top_level_and_child() {
    assert_eq!(declaration_key(b"", b"unit").unwrap(), b"_decl/unit");
    assert_eq!(
        declaration_key(b"unit", b"scope").unwrap(),
        b"_decl/unit/scope"
    );
    assert_eq!(
        declaration_key(b"unit/lane", b"journal").unwrap(),
        b"_decl/unit/lane/journal"
    );
    assert_eq!(declaration_key(b"", b"rhythm").unwrap(), b"_decl/rhythm");
    assert_eq!(
        parse_declaration_key(b"_decl/idea"),
        Some((Vec::new(), b"idea".to_vec()))
    );
    assert_eq!(
        parse_declaration_key(b"_decl/unit/scope"),
        Some((b"unit".to_vec(), b"scope".to_vec()))
    );
    assert_eq!(
        parse_declaration_key(b"_decl/unit/lane/journal"),
        Some((b"unit/lane".to_vec(), b"journal".to_vec()))
    );
    assert_eq!(parse_declaration_key(b"_trace/x/1"), None);
    assert_eq!(parse_declaration_key(b"_decl"), None);
    assert_eq!(DECL_AREA, b"_decl");
    assert_eq!(TRACE_AREA, b"_trace");

    let mut rec = parse(IDEA_DECL);
    rec.module = b"unit".to_vec();
    rec.parent = b"unit".to_vec();
    rec.name = b"scope".to_vec();
    assert_eq!(rec.key().unwrap(), b"_decl/unit/scope");
    assert_eq!(rec.trace_key(1).unwrap(), b"_trace/_decl/unit/scope/1");
}

#[test]
fn declaration_record_refuses_missing_mechanical_fields_and_bad_shapes() {
    let without_born = String::from_utf8(IDEA_DECL.to_vec())
        .unwrap()
        .replace("_born: \"2026-12-20T08:00:00.000000Z\"\n", "");
    let e = DeclarationRecord::parse(without_born.as_bytes()).unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::DeclarationMechanicalMissing {
            field: b"_born".to_vec()
        }
    );
    let bad_version = String::from_utf8(IDEA_DECL.to_vec())
        .unwrap()
        .replace("_version: \"1\"", "_version: \"zero\"");
    let e = DeclarationRecord::parse(bad_version.as_bytes()).unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::DeclarationMechanicalValue {
            field: b"_version".to_vec(),
            value: b"zero".to_vec()
        }
    );
    assert_eq!(e.code, ERR_SCHEMA_VIOLATION);
}

#[test]
fn declaration_record_validates_identity_minting_remove_and_unknown_fields() {
    let text = String::from_utf8(IDEA_DECL.to_vec()).unwrap();
    let bad_parent = text.replace("parent: \"\"", "parent: \"_bad\"");
    let e = DeclarationRecord::parse(bad_parent.as_bytes()).unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::DeclarationPathShape {
            value: b"_bad".to_vec()
        }
    );
    let bad_name = text.replace("name: \"idea\"", "name: \"Bad Name\"");
    let e = DeclarationRecord::parse(bad_name.as_bytes()).unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::DeclarationPathShape {
            value: b"Bad Name".to_vec()
        }
    );
    let bad_module = text.replace("module: \"ideas\"", "module: \"-ideas\"");
    let e = DeclarationRecord::parse(bad_module.as_bytes()).unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::DeclarationModuleShape {
            module: b"-ideas".to_vec()
        }
    );
    let bad_minting = text.replace("minting: \"given\"", "minting: \"drawn\"");
    let e = DeclarationRecord::parse(bad_minting.as_bytes()).unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::DeclarationMinting {
            value: b"drawn".to_vec()
        }
    );
    let bad_remove = text.replace("remove: \"never\"", "remove: \"sometimes\"");
    let e = DeclarationRecord::parse(bad_remove.as_bytes()).unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::DeclarationRemove {
            value: b"sometimes".to_vec()
        }
    );
    let unknown = format!("{text}colour: \"red\"\n");
    let e = DeclarationRecord::parse(unknown.as_bytes()).unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::DeclarationUnknown {
            field: b"colour".to_vec()
        }
    );
    let block_module = text.replace("module: \"ideas\"", "module ::\n  ideas");
    let e = DeclarationRecord::parse(block_module.as_bytes()).unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::DeclarationShape {
            field: b"module".to_vec()
        }
    );
}

#[test]
fn declaration_names_are_unique_per_parent_in_a_module() {
    let a = parse(IDEA_DECL);
    let b = parse(IDEA_DECL);
    let e = check_unique_per_parent(&[a.clone(), b]).unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::DeclarationDuplicate {
            module: b"ideas".to_vec(),
            parent: Vec::new(),
            name: b"idea".to_vec()
        }
    );
    assert_eq!(e.code, ERR_ENTITY_EXISTS);

    let mut other_parent = a.clone();
    other_parent.parent = b"unit".to_vec();
    check_unique_per_parent(&[a.clone(), other_parent]).unwrap();
    let mut other_module = a.clone();
    other_module.module = b"store".to_vec();
    check_unique_per_parent(&[a, other_module]).unwrap();
}

#[test]
fn store_alias_reads_its_declaration_key_and_trace_path_fits() {
    assert_eq!(
        store_alias_key(b"containers/detail"),
        Some(b"_decl/detail".to_vec())
    );
    assert_eq!(store_alias_key(b"containers/a/b"), None);
    assert_eq!(store_alias_key(b"detail"), None);
    assert_eq!(
        declaration_read_key(b"store", b"containers/detail"),
        Some(b"_decl/detail".to_vec())
    );
    assert_eq!(declaration_read_key(b"unit", b"containers/detail"), None);
    assert_eq!(
        declaration_read_key(b"store", b"_decl/idea"),
        Some(b"_decl/idea".to_vec())
    );
    assert_eq!(
        declaration_trace_key(b"_decl/unit/scope", 2),
        b"_trace/_decl/unit/scope/2"
    );
    assert_eq!(
        ctx_core::store_rule::key::reserved_area(b"_decl/unit/scope"),
        Some(ReservedArea::Decl)
    );
}
