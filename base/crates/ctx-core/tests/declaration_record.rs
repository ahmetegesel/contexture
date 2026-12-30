//! Declarations as records called directly: the declaration record's shape and grammar, its
//! canonical emitted bytes, its key layouts, its mechanical fields, uniqueness per parent, the
//! store read alias, and its trace key. Pure: no storage, file, process, or clock.

#![cfg(test)]

use ctx_core::contract::ERR_ENTITY_EXISTS;
use ctx_core::record_write::declaration::{
    check_declaration_change, check_unique_per_parent, declaration_key, declaration_kind,
    declaration_read_key, declaration_trace_key, parse_declaration_key, read_declaration_record,
    store_alias_key, DeclarationRecord, DECL_AREA, TRACE_AREA,
};
use ctx_core::record_write::mechanical::Change;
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
fn a_declaration_remove_line_says_never_or_free_and_absence_is_retired() {
    let text = String::from_utf8(IDEA_DECL.to_vec()).expect("utf8");
    let free = text.replace("remove: \"never\"", "remove: \"free\"");
    let rec = parse(free.as_bytes());
    assert_eq!(rec.remove.as_deref(), Some(&b"free"[..]));
    assert_eq!(rec.emit(), free.as_bytes());
    let decl = rec.decl().expect("declaration");
    assert!(decl.names_free());
    assert!(!decl.remove_never());
    let absent = text.replace("remove: \"never\"\n", "");
    let rec = parse(absent.as_bytes());
    assert_eq!(rec.remove, None);
    assert_eq!(rec.emit(), absent.as_bytes());
    let decl = rec.decl().expect("declaration");
    assert!(!decl.names_free());
    assert!(!decl.remove_never());
    let built = DeclarationRecord::new(b"store", b"", b"memo", b"one memo", b"given")
        .with_remove_free()
        .emit();
    assert!(String::from_utf8_lossy(&built).contains("remove: \"free\"\n"));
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
    assert!(decl.remove_never());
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

const UNIT_NOTE_DECL: &[u8] = b"module: \"unit\"
parent: \"unit\"
name: \"note\"
description: \"one note\"
minting: \"generated\"
fields: \"text: required block\"
remove: \"never\"
_born: \"2026-12-20T08:00:00.000000Z\"
_changed: \"2026-12-20T08:00:00.000000Z\"
_change: \"not_said\"
_version: \"1\"
";

const UNIT_JOURNAL_DECL: &[u8] = b"module: \"unit\"
parent: \"unit/lane\"
name: \"journal\"
description: \"a lane's journal\"
minting: \"generated\"
fields: \"what: required block\"
remove: \"never\"
_born: \"2026-12-20T08:00:00.000000Z\"
_changed: \"2026-12-20T08:00:00.000000Z\"
_change: \"not_said\"
_version: \"1\"
";

#[test]
fn declaration_refuses_block_shaped_fields_and_moves() {
    let block_fields = b"module: \"ideas\"
parent: \"\"
name: \"idea\"
description: \"one idea\"
minting: \"given\"
fields ::
  what: required block
_born: \"2026-12-20T08:00:00.000000Z\"
_changed: \"2026-12-20T08:00:00.000000Z\"
_change: \"not_said\"
_version: \"1\"
";
    let e = DeclarationRecord::parse(block_fields).unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::DeclarationShape {
            field: b"fields".to_vec()
        }
    );
    assert_eq!(e.code, ERR_SCHEMA_VIOLATION);

    let block_moves = b"module: \"ideas\"
parent: \"\"
name: \"idea\"
description: \"one idea\"
minting: \"given\"
moves ::
  pick from OPEN to PICKED
_born: \"2026-12-20T08:00:00.000000Z\"
_changed: \"2026-12-20T08:00:00.000000Z\"
_change: \"not_said\"
_version: \"1\"
";
    let e = DeclarationRecord::parse(block_moves).unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::DeclarationShape {
            field: b"moves".to_vec()
        }
    );
    assert_eq!(e.code, ERR_SCHEMA_VIOLATION);
}

#[test]
fn declaration_identity_must_match_its_namespace_and_key() {
    let text = String::from_utf8(IDEA_DECL.to_vec()).unwrap();
    let rec = DeclarationRecord::parse_at(b"ideas", b"_decl/idea", IDEA_DECL).expect("identity");
    rec.matches_identity(b"ideas", b"_decl/idea")
        .expect("match");

    // module mismatch: the record says ideas, the namespace says store
    let e = DeclarationRecord::parse_at(b"store", b"_decl/idea", IDEA_DECL).unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::DeclarationModuleShape {
            module: b"ideas".to_vec()
        }
    );
    assert_eq!(e.code, ERR_SCHEMA_VIOLATION);
    let e = read_declaration_record(b"store", b"_decl/idea", IDEA_DECL).unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::DeclarationModuleShape {
            module: b"ideas".to_vec()
        }
    );

    // parent mismatch: parent says unit, so the record's key is _decl/unit/idea, not _decl/idea
    let parent_unit = text.replace("parent: \"\"", "parent: \"unit\"");
    let e =
        DeclarationRecord::parse_at(b"ideas", b"_decl/idea", parent_unit.as_bytes()).unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::DeclarationPathShape {
            value: b"_decl/idea".to_vec()
        }
    );
    DeclarationRecord::parse_at(b"ideas", b"_decl/unit/idea", parent_unit.as_bytes())
        .expect("matching parent path");
    let e = read_declaration_record(b"ideas", b"_decl/idea", parent_unit.as_bytes()).unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::DeclarationPathShape {
            value: b"_decl/idea".to_vec()
        }
    );

    // key mismatch: the record's name is idea, the key names other
    let e = DeclarationRecord::parse_at(b"ideas", b"_decl/other", IDEA_DECL).unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::DeclarationPathShape {
            value: b"_decl/other".to_vec()
        }
    );
    let e = read_declaration_record(b"ideas", b"_decl/other", IDEA_DECL).unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::DeclarationPathShape {
            value: b"_decl/other".to_vec()
        }
    );

    // the store module's containers alias resolves to the store declaration at _decl/<name>
    let store_rec = text
        .replace("module: \"ideas\"", "module: \"store\"")
        .replace("name: \"idea\"", "name: \"detail\"");
    read_declaration_record(b"store", b"containers/detail", store_rec.as_bytes())
        .expect("store alias reads its declaration record");
    let e = read_declaration_record(b"store", b"containers/Bad Name", store_rec.as_bytes())
        .unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::DeclarationPathShape {
            value: b"containers/Bad Name".to_vec()
        }
    );
}

#[test]
fn declaration_keys_refuse_invalid_segments() {
    assert_eq!(parse_declaration_key(b"_decl/Bad Name"), None);
    assert_eq!(parse_declaration_key(b"_decl/_bad"), None);
    assert_eq!(parse_declaration_key(b"_decl/unit/_scope"), None);
    assert_eq!(parse_declaration_key(b"_decl/unit/scope name"), None);
    assert_eq!(store_alias_key(b"containers/Bad Name"), None);
    assert_eq!(store_alias_key(b"containers/_bad"), None);
    assert_eq!(declaration_read_key(b"store", b"containers/Bad Name"), None);
    assert_eq!(declaration_read_key(b"store", b"_decl/Bad Name"), None);
    assert_eq!(declaration_read_key(b"store", b"_decl/_idea"), None);
}

#[test]
fn declaration_decl_sets_the_full_parent_and_name_container_path() {
    let note = parse(UNIT_NOTE_DECL);
    assert_eq!(note.decl().expect("decl").container, b"unit/note".to_vec());
    let journal = parse(UNIT_JOURNAL_DECL);
    assert_eq!(
        journal.decl().expect("decl").container,
        b"unit/lane/journal".to_vec()
    );
}

#[test]
fn declaration_mechanical_times_must_hold_the_pinned_shape() {
    let text = String::from_utf8(IDEA_DECL.to_vec()).unwrap();
    let bad_born = text.replace("_born: \"2026-12-20T08:00:00.000000Z\"", "_born: \"x\"");
    let e = DeclarationRecord::parse(bad_born.as_bytes()).unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::DeclarationMechanicalValue {
            field: b"_born".to_vec(),
            value: b"x".to_vec()
        }
    );
    assert_eq!(e.code, ERR_SCHEMA_VIOLATION);
    let bad_changed = text.replace(
        "_changed: \"2026-12-20T08:00:00.000000Z\"",
        "_changed: \"2026-12-20T08:00:00Z\"",
    );
    let e = DeclarationRecord::parse(bad_changed.as_bytes()).unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::DeclarationMechanicalValue {
            field: b"_changed".to_vec(),
            value: b"2026-12-20T08:00:00Z".to_vec()
        }
    );
    let bad_month = text.replace(
        "_born: \"2026-12-20T08:00:00.000000Z\"",
        "_born: \"2026-13-20T08:00:00.000000Z\"",
    );
    assert!(DeclarationRecord::parse(bad_month.as_bytes()).is_err());
    let bad_empty = text.replace(
        "_changed: \"2026-12-20T08:00:00.000000Z\"",
        "_changed: \"\"",
    );
    assert!(DeclarationRecord::parse(bad_empty.as_bytes()).is_err());
}

#[test]
fn declaration_change_refuses_the_never_fields_and_traces_the_other_four() {
    let old = parse(IDEA_DECL);
    let kind = declaration_kind(b"_decl/idea");
    for name in [&b"module"[..], b"parent", b"name", b"minting"] {
        let fd = kind.field(name).expect("a declaration field");
        assert!(fd.never, "{:?} never changes", name);
    }
    for name in [&b"description"[..], b"fields", b"moves", b"remove"] {
        let fd = kind.field(name).expect("a declaration field");
        assert!(!fd.never, "{:?} changes in place", name);
    }
    let text = String::from_utf8(IDEA_DECL.to_vec()).unwrap();

    let never_cases: [(&[u8], String); 4] = [
        (
            b"module",
            text.replace("module: \"ideas\"", "module: \"store\""),
        ),
        (b"parent", text.replace("parent: \"\"", "parent: \"unit\"")),
        (b"name", text.replace("name: \"idea\"", "name: \"note\"")),
        (
            b"minting",
            text.replace("minting: \"given\"", "minting: \"generated\""),
        ),
    ];
    for (field, changed) in never_cases {
        let new = parse(changed.as_bytes());
        let e = check_declaration_change(
            &old,
            &new,
            b"2026-12-25T10:05:44.006117Z",
            Change::Changed,
            Some(b"reworded"),
            &ctx_core::job::Caller::none(),
        )
        .unwrap_err();
        assert_eq!(e.code, ERR_SCHEMA_VIOLATION);
        assert_eq!(
            e.kind,
            StoreTextKind::NeverFieldChanged {
                field: field.to_vec(),
                container: b"_decl/idea".to_vec()
            }
        );
    }

    // equal declared content leaves no trace
    assert_eq!(
        check_declaration_change(
            &old,
            &old,
            b"2026-12-25T10:05:44.006117Z",
            Change::NotSaid,
            None,
            &ctx_core::job::Caller::none()
        ),
        Ok(None)
    );

    let at = b"2026-12-25T10:05:44.006117Z";
    let accepted: [(&[u8], String); 4] = [
        (
            b"description",
            text.replace(
                "description: \"one idea in the dump, kept until a unit picks it up or the human drops it\"",
                "description: \"one idea kept in the dump\"",
            ),
        ),
        (
            b"fields",
            text.replace(
                "fields: \"why: optional block\"",
                "fields: \"why: optional block never\"",
            ),
        ),
        (
            b"moves",
            text.replace(
                "moves: \"drop from OPEN to DROPPED needs reason\"",
                "moves: \"drop from OPEN to DROPPED needs reason, why\"",
            ),
        ),
        (b"remove", text.replace("remove: \"never\"\n", "")),
    ];
    let old_fp = ctx_core::sha256::hex(IDEA_DECL);
    for (field, changed) in accepted {
        let new = parse(changed.as_bytes());
        let ended = check_declaration_change(
            &old,
            &new,
            at,
            Change::Changed,
            Some(b"reworded"),
            &ctx_core::job::Caller::none(),
        )
        .expect("accepted declaration change")
        .expect("a trace for the change");
        assert_eq!(ended.version, 1);
        assert_eq!(ended.trace_key, declaration_trace_key(b"_decl/idea", 1));
        assert_eq!(ended.trace_key, b"_trace/_decl/idea/1".to_vec());
        let trace_text = String::from_utf8(ended.trace).expect("trace utf8");
        assert!(
            trace_text.contains("record: \"ideas#_decl/idea\"\n"),
            "{:?}",
            String::from_utf8_lossy(field)
        );
        assert!(trace_text.contains("version: \"1\"\n"));
        assert!(trace_text.contains(&format!("at: \"{}\"\n", String::from_utf8_lossy(at))));
        assert!(trace_text.contains("change: \"changed\"\n"));
        assert!(trace_text.contains("why: \"reworded\"\n"));
        assert!(trace_text.contains(&format!(
            "fingerprint: \"{}\"\n",
            String::from_utf8_lossy(&old_fp)
        )));
        assert!(trace_text.contains("whole ::\n  module: \"ideas\"\n"));
    }
}
