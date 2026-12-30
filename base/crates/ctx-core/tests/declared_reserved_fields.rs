//! The declared field names the docs declarations use (`id`, `type`, `ref`) and the
//! declaration-aware split of the declared `ref` field from the built-in `ref` lines: direct
//! cases over the shipped docs declarations, the declaration grammar's relaxed reserved names,
//! and the private door's whole-record write, validation, and canonical stored order.

#![cfg(test)]

use ctx_core::contract::{
    AddressOutcome, Ask, Data, Decision, GroupAnswer, Lacked, RefusalKind, Write,
    ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
};
use ctx_core::record_write::declaration::DeclarationRecord;
use ctx_core::record_write::door::{decide_door, RecordDoor};
use ctx_core::store_text::{
    conforms, decl_check, effective, Decl, Field, StoreTextError, StoreTextKind,
    ERR_SCHEMA_VIOLATION,
};

const DOCS_DECLARATIONS: [(&str, &[u8]); 25] = [
    (
        "areas",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/areas"),
    ),
    (
        "build",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/build"),
    ),
    (
        "caveats",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/caveats"),
    ),
    (
        "components",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/components"),
    ),
    (
        "contract",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/contract"),
    ),
    (
        "data_flow",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/data_flow"),
    ),
    (
        "debug",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/debug"),
    ),
    (
        "dependencies",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/dependencies"),
    ),
    (
        "dependency_rules",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/dependency_rules"),
    ),
    (
        "deployables",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/deployables"),
    ),
    (
        "doc",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/doc"),
    ),
    (
        "edges",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/edges"),
    ),
    (
        "layers",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/layers"),
    ),
    (
        "member_source",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/member_source"),
    ),
    (
        "members",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/members"),
    ),
    (
        "observability",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/observability"),
    ),
    (
        "patterns",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/patterns"),
    ),
    (
        "pitfalls",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/pitfalls"),
    ),
    (
        "repo_version",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/repo_version"),
    ),
    (
        "responsibilities",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/responsibilities"),
    ),
    (
        "rule",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/rule"),
    ),
    (
        "run",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/run"),
    ),
    (
        "see_also",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/see_also"),
    ),
    (
        "stages",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/stages"),
    ),
    (
        "test",
        include_bytes!("../../../../extensions/docs-discipline/.contexture/extensions/modules/docs/declarations/test"),
    ),
];

#[test]
fn all_25_docs_declarations_parse_at_their_declaration_keys() {
    assert_eq!(
        DOCS_DECLARATIONS.len(),
        25,
        "the docs extension ships 25 declarations"
    );
    let mut names: Vec<String> = Vec::new();
    for (name, bytes) in DOCS_DECLARATIONS {
        let rec = DeclarationRecord::parse(bytes).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(rec.module, b"docs");
        let key = rec.key().expect("declaration key");
        let at = DeclarationRecord::parse_at(b"docs", &key, bytes)
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(at.name, rec.name);
        names.push(String::from_utf8(rec.name.clone()).expect("declaration name is UTF-8"));
    }
    names.sort();
    let expected = [
        "areas",
        "build",
        "caveats",
        "components",
        "contract",
        "data_flow",
        "debug",
        "dependencies",
        "dependency_rules",
        "deployables",
        "doc",
        "edges",
        "layers",
        "member_source",
        "members",
        "observability",
        "patterns",
        "pitfalls",
        "repo_version",
        "responsibilities",
        "rule",
        "run",
        "see_also",
        "stages",
        "test",
    ];
    assert_eq!(names, expected);
}

const NOW: &[u8] = b"2026-12-25T09:40:03.120544Z";
const DAY: &[u8] = b"2026-12-25";
const OLD_AT: &[u8] = b"2026-12-25T09:00:00.000001Z";

fn mech() -> Vec<Field> {
    vec![
        Field::line(b"_born", vec![OLD_AT.to_vec()]),
        Field::line(b"_changed", vec![OLD_AT.to_vec()]),
        Field::line(b"_change", vec![b"not_said".to_vec()]),
        Field::line(b"_version", vec![b"1".to_vec()]),
    ]
}

fn see_also_decl() -> Vec<u8> {
    DeclarationRecord::new(b"docs", b"doc", b"see_also", b"a see also entry", b"given")
        .with_fields(vec![
            b"ref: required line never".to_vec(),
            b"why: required line".to_vec(),
        ])
        .with_mechanical(mech())
        .emit()
}

fn see_also_record(declared_ref: &str, why: &str, built_in: Option<&str>) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(format!("ref: \"{declared_ref}\"\n").as_bytes());
    out.extend_from_slice(format!("why: \"{why}\"\n").as_bytes());
    if let Some(r) = built_in {
        out.extend_from_slice(format!("ref: \"{r}\"\n").as_bytes());
    }
    out.extend_from_slice(
        b"_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    out
}

struct Fixture {
    values: Vec<(Vec<u8>, Option<Vec<u8>>)>,
    addresses: Vec<(Vec<u8>, AddressOutcome)>,
}

impl Fixture {
    fn new() -> Fixture {
        Fixture {
            values: Vec::new(),
            addresses: Vec::new(),
        }
    }

    fn put(mut self, key: &[u8], value: Option<&[u8]>) -> Fixture {
        self.values.push((key.to_vec(), value.map(<[u8]>::to_vec)));
        self
    }

    fn address(mut self, r: &str, outcome: AddressOutcome) -> Fixture {
        self.addresses.push((r.as_bytes().to_vec(), outcome));
        self
    }

    fn value(&self, key: &[u8]) -> Option<Vec<u8>> {
        self.values
            .iter()
            .find(|(k, _)| k.as_slice() == key)
            .and_then(|(_, v)| v.clone())
    }

    fn outcome(&self, address: &[u8]) -> AddressOutcome {
        self.addresses
            .iter()
            .find(|(a, _)| a.as_slice() == address)
            .map(|(_, o)| *o)
            .unwrap_or(AddressOutcome::Missing)
    }
}

fn drive(door: &RecordDoor<'_>, fx: &Fixture) -> Decision {
    let mut data = Data::new();
    loop {
        match decide_door(door, &data) {
            Decision::Lacked(Lacked::Group { keys }) => {
                let values: Vec<Option<Vec<u8>>> =
                    keys.iter().map(|k| fx.value(k.as_bytes())).collect();
                data.add(Ask::Group {
                    keys,
                    answer: GroupAnswer::Keys(values),
                });
            }
            Decision::Lacked(Lacked::Address { address }) => {
                let outcome = fx.outcome(address.as_bytes());
                data.add(Ask::Address {
                    address,
                    answer: Ok(outcome),
                });
            }
            other => return other,
        }
    }
}

fn created_bytes(decision: Decision) -> Vec<u8> {
    match decision {
        Decision::Planned(plan) => match plan.writes.into_iter().next().expect("one action") {
            Write::PutIf { value, .. } => value,
            other => panic!("expected a PutIf, got {other:?}"),
        },
        other => panic!("expected a plan, got {other:?}"),
    }
}

#[test]
fn declaration_grammar_allows_the_relaxed_names_and_refuses_mechanical_names_and_prefixes() {
    for name in [
        "id",
        "type",
        "json",
        "limit",
        "mode",
        "container",
        "unset",
        "stdin",
    ] {
        let line = format!("{name}: optional line");
        let lines: Vec<&[u8]> = vec![line.as_bytes()];
        assert!(
            decl_check(&lines).is_ok(),
            "{name} should be an allowed field name"
        );
    }
    assert!(decl_check(&[b"ref: required line"]).is_ok());
    assert_eq!(
        decl_check(&[b"ref: optional line"]).unwrap_err().kind,
        StoreTextKind::FieldGrammar {
            field: b"ref".to_vec()
        }
    );
    for name in ["_born", "_changed", "_change", "_version"] {
        let line = format!("{name}: optional line");
        let lines: Vec<&[u8]> = vec![line.as_bytes()];
        assert_eq!(
            decl_check(&lines).unwrap_err().kind,
            StoreTextKind::FieldNameShape {
                field: name.as_bytes().to_vec()
            }
        );
    }
    for name in ["add-x", "remove-x"] {
        let line = format!("{name}: optional line");
        let lines: Vec<&[u8]> = vec![line.as_bytes()];
        assert_eq!(
            decl_check(&lines).unwrap_err().kind,
            StoreTextKind::FieldReserved {
                field: name.as_bytes().to_vec()
            }
        );
    }
    let bytes = see_also_decl();
    let rec = DeclarationRecord::parse_at(b"docs", b"_decl/doc/see_also", &bytes)
        .expect("see_also declaration parses with its declared ref");
    let decl = rec.decl().expect("declaration");
    assert!(decl.declares_ref());
    assert_eq!(decl.declared_ref_count(), 1);
}

#[test]
fn door_splits_declared_ref_first_and_built_in_refs_after_and_walks_only_built_in_refs() {
    let wire = b"item=record\ncontainer=doc/see_also\naddress=workspace/demo/see_also/extensions\nif-version=absent\nref: \"extensions\"\nwhy: \"the extension frame\"\nref: \"unit#a/note/n1\"\n";
    let decl = see_also_decl();
    let fx = Fixture::new()
        .put(b"_decl/doc/see_also", Some(&decl))
        .put(b"workspace/demo/see_also/extensions", None)
        .put(b"_trace/workspace/demo/see_also/extensions/removed", None)
        .address("unit#a/note/n1", AddressOutcome::Seen);
    let door = RecordDoor {
        module: b"docs",
        wire,
        now: NOW,
        date: DAY,
        caller: &ctx_core::job::Caller::none(),
    };
    let value = created_bytes(drive(&door, &fx));
    let expected = b"ref: \"extensions\"\nwhy: \"the extension frame\"\nref: \"unit#a/note/n1\"\n_born: \"2026-12-25T09:40:03.120544Z\"\n_changed: \"2026-12-25T09:40:03.120544Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    assert_eq!(value, expected);

    // The declared ref value is not a reference line: it must not be walked as an address. A
    // request with only the declared ref and no address answers succeeds.
    let declared_only_wire = b"item=record\ncontainer=doc/see_also\naddress=workspace/demo/see_also/extensions\nif-version=absent\nref: \"extensions\"\nwhy: \"the extension frame\"\n";
    let declared_only_door = RecordDoor {
        module: b"docs",
        wire: declared_only_wire,
        now: NOW,
        date: DAY,
        caller: &ctx_core::job::Caller::none(),
    };
    let no_walk = Fixture::new()
        .put(b"_decl/doc/see_also", Some(&decl))
        .put(b"workspace/demo/see_also/extensions", None)
        .put(b"_trace/workspace/demo/see_also/extensions/removed", None);
    let value = created_bytes(drive(&declared_only_door, &no_walk));
    assert_eq!(
        value,
        b"ref: \"extensions\"\nwhy: \"the extension frame\"\n_born: \"2026-12-25T09:40:03.120544Z\"\n_changed: \"2026-12-25T09:40:03.120544Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );

    // A missing built-in ref target refuses, proving the later ref line is the walked one.
    let missing = Fixture::new()
        .put(b"_decl/doc/see_also", Some(&decl))
        .put(b"workspace/demo/see_also/extensions", None)
        .put(b"_trace/workspace/demo/see_also/extensions/removed", None);
    match drive(&door, &missing) {
        Decision::Refused(r) => {
            assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
            assert!(matches!(r.kind, RefusalKind::RefTargetMissing { .. }));
        }
        other => panic!("expected ref target refusal, got {other:?}"),
    }
}

#[test]
fn declared_ref_never_rule_ignores_built_in_refs_and_refuses_a_changed_declared_ref() {
    let decl = see_also_decl();
    let old = see_also_record("extensions", "the extension frame", Some("unit#a/note/n1"));
    let base_fx = || {
        Fixture::new()
            .put(b"_decl/doc/see_also", Some(&decl))
            .put(b"workspace/demo/see_also/extensions", Some(&old))
            .put(b"_trace/workspace/demo/see_also/extensions/removed", None)
            .address("unit#a/note/n1", AddressOutcome::Seen)
    };
    let update = |declared: &str, why: &str| {
        format!(
            "item=record\ncontainer=doc/see_also\naddress=workspace/demo/see_also/extensions\nif-version=1\nhow=changed\nwhy=a correction\nref: \"{declared}\"\nwhy: \"{why}\"\nref: \"unit#a/note/n1\"\n"
        )
    };
    fn door_for(wire: &[u8]) -> RecordDoor<'_> {
        static NONE: ctx_core::job::Caller = ctx_core::job::Caller::none();
        RecordDoor {
            module: b"docs",
            wire,
            now: NOW,
            date: DAY,
            caller: &NONE,
        }
    }

    // Changing only why with the declared ref unchanged is allowed and keeps canonical order.
    let ok_wire = update("extensions", "the corrected frame");
    let plan = drive(&door_for(ok_wire.as_bytes()), &base_fx());
    let Decision::Planned(plan) = plan else {
        panic!("expected plan, got {plan:?}");
    };
    assert_eq!(plan.writes.len(), 2, "the change and its trace");
    let Write::PutIf { value, .. } = &plan.writes[0] else {
        panic!("expected put");
    };
    let text = String::from_utf8(value.clone()).expect("utf8");
    let declared = text.find("ref: \"extensions\"").expect("declared ref");
    let why = text.find("why: \"the corrected frame\"").expect("why");
    let built_in = text.find("ref: \"unit#a/note/n1\"").expect("built-in ref");
    let born = text.find("_born: ").expect("born");
    assert!(
        declared < why && why < built_in && built_in < born,
        "canonical split order: {text}"
    );

    // Changing the declared ref refuses the never rule even when the why is unchanged.
    let bad_wire = update("changed-extension", "the extension frame");
    match drive(&door_for(bad_wire.as_bytes()), &base_fx()) {
        Decision::Refused(r) => {
            assert_eq!(r.code, ERR_SCHEMA_VIOLATION);
            assert!(
                matches!(
                    r.kind,
                    RefusalKind::StoreGrammar {
                        kind: StoreTextKind::NeverFieldChanged { .. },
                        ..
                    }
                ),
                "{:?}",
                r.kind
            );
        }
        other => panic!("expected never refusal, got {other:?}"),
    }
}

#[test]
fn validation_conforms_and_effective_treat_the_first_ref_as_declared() {
    let decl = Decl::parse_declaration::<&[u8]>(
        &[b"ref: required line never", b"why: required line"],
        &[],
        None,
    )
    .expect("declaration");
    assert!(decl.declares_ref());
    let core = b"ref: \"extensions\"\nwhy: \"why\"\nref: \"unit#a/note/n1\"\n";
    assert_eq!(conforms(&decl, core).expect("conforms"), Vec::new());
    assert_eq!(effective(&decl, core).expect("effective"), core.to_vec());
    let record = see_also_record("extensions", "why", Some("unit#a/note/n1"));
    let e: StoreTextError = ctx_core::store_text::apply(
        &decl,
        &record,
        &[ctx_core::store_text::Action::Set(
            b"ref".to_vec(),
            b"changed".to_vec(),
        )],
        DAY,
    )
    .unwrap_err();
    assert!(matches!(e.kind, StoreTextKind::NeverFieldChanged { .. }));
}

#[test]
fn declaring_reserved_words_parse_and_round_trip_through_a_declaration_record() {
    let decl = DeclarationRecord::new(b"docs", b"doc", b"caveats", b"caveats", b"given")
        .with_fields(vec![
            b"id: required line never".to_vec(),
            b"type: required line".to_vec(),
            b"ref: required line".to_vec(),
        ])
        .with_mechanical(mech())
        .emit();
    let rec = DeclarationRecord::parse_at(b"docs", b"_decl/doc/caveats", &decl)
        .expect("reserved words allowed");
    assert_eq!(rec.emit(), decl);
    let d = rec.decl().expect("decl");
    assert!(d.declares_ref());
    assert!(d.field(b"id").expect("id").never);
    assert!(d.field(b"type").expect("type").required);
}

#[test]
fn declaring_ref_as_a_list_is_refused_while_a_single_declared_ref_stands() {
    let lines: Vec<&[u8]> = vec![b"ref: optional line list"];
    let e = decl_check(&lines).expect_err("a list ref declaration refuses");
    assert_eq!(e.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        e.kind,
        StoreTextKind::FieldGrammar {
            field: b"ref".to_vec()
        }
    );
    let e = Decl::parse_declaration::<&[u8]>(&[b"ref: optional line list"], &[], None)
        .expect_err("the declaration reader refuses a list ref");
    assert_eq!(
        e.kind,
        StoreTextKind::FieldGrammar {
            field: b"ref".to_vec()
        }
    );
    let e = Decl::parse_declaration::<&[u8]>(&[b"ref: optional line"], &[], None)
        .expect_err("an optional declared ref is refused");
    assert_eq!(
        e.kind,
        StoreTextKind::FieldGrammar {
            field: b"ref".to_vec()
        }
    );
    let e = Decl::parse_declaration::<&[u8]>(&[b"ref: required line list"], &[], None)
        .expect_err("a list ref declaration refuses");
    assert_eq!(
        e.kind,
        StoreTextKind::FieldGrammar {
            field: b"ref".to_vec()
        }
    );
    let d = Decl::parse_declaration::<&[u8]>(&[b"ref: required line"], &[], None)
        .expect("a single required declared ref parses");
    assert!(d.declares_ref());
    assert_eq!(d.declared_ref_count(), 1);
}

#[test]
fn reference_fields_returns_declared_q8_names_only_in_declaration_order() {
    let decl = Decl::parse_declaration::<&[u8]>(
        &[
            b"objective: optional line",
            b"finding: optional line",
            b"description: optional line",
            b"about: optional line list",
            b"ref: required line",
            b"child: optional line",
        ],
        &[],
        None,
    )
    .expect("declaration");
    assert_eq!(
        decl.reference_fields(),
        vec![b"finding".to_vec(), b"about".to_vec(), b"child".to_vec()]
    );
}
