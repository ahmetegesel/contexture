//! Direct cases of the stored record codec: every container shape round-trips emit and parse,
//! validation enforces the declaration, the never rule refuses a changed field, and malformed
//! stored text is refused.
#![cfg(test)]

use docs_core::declarations;
use docs_core::records::{
    self, Decl, DeclField, FieldShape, FieldValue, Mechanical, RawField, Record, Validated,
};

fn sample_value(field: &DeclField) -> FieldValue {
    match field.shape {
        FieldShape::Block => {
            FieldValue::Block(format!("first line of {}\nsecond line", field.name))
        }
        FieldShape::List => {
            FieldValue::List(vec![format!("one-{}", field.name), "two".to_string()])
        }
        FieldShape::Line => {
            let value = if let Some(first) = field.one_of.first() {
                first.clone()
            } else {
                match field.name.as_str() {
                    "slug" => "demo".to_string(),
                    "repo" => "workspace".to_string(),
                    "id" => "demo-r1".to_string(),
                    "order" => "1".to_string(),
                    "version" => "1".to_string(),
                    "points_to" => "demo".to_string(),
                    other => format!("value-of-{other}"),
                }
            };
            FieldValue::Line(value)
        }
    }
}

fn sample_record(decl: &Decl) -> Validated {
    Validated {
        fields: decl
            .fields
            .iter()
            .map(|field| (field.name.clone(), sample_value(field)))
            .collect(),
        refs: vec!["unit#demo/entry/e".to_string()],
        mechanical: Mechanical {
            born: None,
            changed: None,
            change: "not_said".to_string(),
            version: 1,
        },
    }
}

#[test]
fn every_container_shape_emits_parses_and_validates_round_trip() {
    for decl in declarations::all() {
        let record = sample_record(&decl);
        let bytes = record.emit(&decl);
        let text = String::from_utf8(bytes.clone()).expect("utf8");
        assert!(
            text.contains("ref: \"unit#demo/entry/e\"\n"),
            "{}",
            decl.name
        );
        assert!(text.contains("_change: \"not_said\"\n"), "{}", decl.name);
        assert!(text.contains("_version: \"1\"\n"), "{}", decl.name);
        assert!(!text.contains("_born"), "{}", decl.name);
        let parsed = records::parse(&bytes).expect("parse");
        let validated = parsed.validate(&decl).expect("validate");
        assert_eq!(validated.fields, record.fields, "{}", decl.name);
        assert_eq!(validated.refs, record.refs, "{}", decl.name);
        assert_eq!(validated.mechanical, record.mechanical, "{}", decl.name);
        assert_eq!(validated.emit(&decl), bytes, "{}", decl.name);
    }
}

#[test]
fn the_stored_order_is_declaration_fields_refs_then_mechanical() {
    let decl = declarations::by_name("doc").expect("doc decl");
    let mut record = sample_record(&decl);
    record.fields.reverse();
    let bytes = record.emit(&decl);
    let text = String::from_utf8(bytes).expect("utf8");
    let kind = text.find("kind: ").expect("kind");
    let slug = text.find("slug: ").expect("slug");
    let children = text.find("children: ").expect("children");
    let reference = text.find("ref: ").expect("ref");
    let change = text.find("_change: ").expect("_change");
    let version = text.find("_version: ").expect("_version");
    assert!(kind < slug && slug < children && children < reference);
    assert!(reference < change && change < version);
}

#[test]
fn migrated_records_omit_unknown_times_and_keep_both_when_known() {
    let decl = declarations::by_name("repo_version").expect("repo_version");
    let mut record = sample_record(&decl);
    record.mechanical = Mechanical::at_birth("2026-12-25T08:00:00.000000Z");
    let bytes = record.emit(&decl);
    let text = String::from_utf8(bytes).expect("utf8");
    assert!(text.contains("_born: \"2026-12-25T08:00:00.000000Z\"\n"));
    assert!(text.contains("_changed: \"2026-12-25T08:00:00.000000Z\"\n"));
    let parsed = records::parse(&record.emit(&decl)).expect("parse");
    assert_eq!(
        parsed.validate(&decl).expect("validate").mechanical,
        record.mechanical
    );
}

#[test]
fn the_unknown_mechanical_omits_times_and_emits_not_said_version_one() {
    let decl = declarations::by_name("repo_version").expect("repo_version");
    let mut record = sample_record(&decl);
    record.mechanical = Mechanical::unknown();
    assert_eq!(record.mechanical.born, None);
    assert_eq!(record.mechanical.changed, None);
    let text = String::from_utf8(record.emit(&decl)).expect("utf8");
    assert!(!text.contains("_born:"));
    assert!(!text.contains("_changed:"));
    assert!(text.contains("_change: \"not_said\"\n"));
    assert!(text.contains("_version: \"1\"\n"));
    let content = String::from_utf8(record.emit_content(&decl)).expect("utf8");
    for field in ["_born", "_changed", "_change", "_version"] {
        assert!(!content.contains(&format!("\n{field}:")), "{content}");
    }
}

#[test]
fn a_list_field_repeats_its_line_and_a_block_field_keeps_its_body() {
    let decl = declarations::by_name("doc").expect("doc decl");
    let record = sample_record(&decl);
    let parsed = records::parse(&record.emit(&decl)).expect("parse");
    assert_eq!(
        parsed.field("sources"),
        Some(&RawField::Line {
            name: "sources".to_string(),
            values: vec!["one-sources".to_string(), "two".to_string()],
        })
    );
    let dump = String::from_utf8(parsed.emit()).expect("utf8");
    assert!(dump.contains("sources: \"one-sources\"\nsources: \"two\"\n"));

    let contract = declarations::by_name("contract").expect("contract decl");
    let record = sample_record(&contract);
    let dump = String::from_utf8(record.emit(&contract)).expect("utf8");
    assert!(dump.contains("detail ::\n  first line of detail\n  second line\n"));
}

#[test]
fn validation_refuses_unknown_fields_missing_fields_bad_shapes_and_bad_values() {
    let doc_decl = declarations::by_name("doc").expect("doc decl");
    let doc = sample_record(&doc_decl);
    let base = String::from_utf8(doc.emit(&doc_decl)).expect("utf8");

    let skeleton = format!("{base}skeleton: \"x\"\n");
    let err = records::parse(skeleton.as_bytes())
        .expect("parse")
        .validate(&doc_decl)
        .expect_err("skeleton refused");
    assert!(err.message.contains("skeleton"), "{}", err.message);

    for forbidden in ["final_newline", "position"] {
        let planted = format!("{base}{forbidden}: \"x\"\n");
        let err = records::parse(planted.as_bytes())
            .expect("parse")
            .validate(&doc_decl)
            .expect_err("field refused");
        assert!(err.message.contains(forbidden), "{}", err.message);
    }

    let missing = base.replace("repo: \"workspace\"\n", "");
    let err = records::parse(missing.as_bytes())
        .expect("parse")
        .validate(&doc_decl)
        .expect_err("missing required");
    assert!(
        err.message.contains("required field 'repo'"),
        "{}",
        err.message
    );

    let bad_kind = base.replace("kind: \"capability\"", "kind: \"nonsense\"");
    let err = records::parse(bad_kind.as_bytes())
        .expect("parse")
        .validate(&doc_decl)
        .expect_err("one-of");
    assert!(err.message.contains("one-of"), "{}", err.message);

    let wrong_shape = base.replace("repo: \"workspace\"", "repo ::\n  workspace");
    let err = records::parse(wrong_shape.as_bytes())
        .expect("parse")
        .validate(&doc_decl)
        .expect_err("wrong shape");
    assert!(err.message.contains("block"), "{}", err.message);

    let bad_change = base.replace("_change: \"not_said\"", "_change: \"maybe\"");
    let err = records::parse(bad_change.as_bytes())
        .expect("parse")
        .validate(&doc_decl)
        .expect_err("bad change");
    assert!(err.message.contains("_change"), "{}", err.message);

    let bad_version = base.replace("_version: \"1\"", "_version: \"zero\"");
    let err = records::parse(bad_version.as_bytes())
        .expect("parse")
        .validate(&doc_decl)
        .expect_err("bad version");
    assert!(err.message.contains("_version"), "{}", err.message);

    let bad_time = base.replace(
        "_change: \"not_said\"",
        "_change: \"not_said\"\n_born: \"2026-12-25 08:00:00\"",
    );
    let err = records::parse(bad_time.as_bytes())
        .expect("parse")
        .validate(&doc_decl)
        .expect_err("bad time");
    assert!(err.message.contains("_born"), "{}", err.message);

    let empty_ref = format!("{base}ref: \"\"\n");
    let err = records::parse(empty_ref.as_bytes())
        .expect("parse")
        .validate(&doc_decl)
        .expect_err("empty ref");
    assert!(err.message.contains("ref"), "{}", err.message);
}

#[test]
fn malformed_stored_text_is_refused_by_the_parser() {
    for bad in [
        "loose line\n",
        "_unknown: \"x\"\n",
        "Repo: \"x\"\n",
        "a ::\n  one\na: \"two\"\n",
        "a ::\n  one\na ::\n  two\n",
        "a: \"unterminated\n",
        "\"no name\": \"x\"\n",
    ] {
        assert!(
            records::parse(bad.as_bytes()).is_err(),
            "should refuse {bad:?}"
        );
    }
    assert_eq!(records::parse(b"").expect("empty"), Record::default());
}

#[test]
fn a_never_field_refuses_a_change_while_an_ordinary_field_can_change() {
    for decl in declarations::all() {
        let old = sample_record(&decl);
        let Some(never) = decl.fields.iter().find(|field| field.never) else {
            continue;
        };
        let mut new = old.clone();
        let replacement = match new.field(&never.name) {
            Some(FieldValue::Line(text)) => FieldValue::Line(format!("{text}-changed")),
            Some(FieldValue::Block(body)) => FieldValue::Block(format!("{body}-changed")),
            Some(FieldValue::List(items)) => FieldValue::List(vec![format!("{items:?}-changed")]),
            None => continue,
        };
        new.set_value(&never.name, replacement);
        let err = new
            .check_never(&old, &decl)
            .expect_err("never field changed");
        assert!(
            err.message.contains(&never.name),
            "{}: {}",
            decl.name,
            err.message
        );

        if let Some(ordinary) = decl.fields.iter().find(|field| !field.never) {
            let mut changed = old.clone();
            let replacement = match changed.field(&ordinary.name) {
                Some(FieldValue::Line(text)) => FieldValue::Line(format!("{text}-changed")),
                Some(FieldValue::Block(body)) => FieldValue::Block(format!("{body}-changed")),
                Some(FieldValue::List(items)) => {
                    FieldValue::List(vec![format!("{items:?}-changed")])
                }
                None => continue,
            };
            changed.set_value(&ordinary.name, replacement);
            assert!(
                changed.check_never(&old, &decl).is_ok(),
                "{}: ordinary field {} should change",
                decl.name,
                ordinary.name
            );
        }
    }
}

#[test]
fn declarations_parse_the_pinned_idea_example_and_refuse_malformed_lines() {
    let text = b"module: \"ideas\"\nparent: \"\"\nname: \"idea\"\ndescription: \"one idea in the dump, kept until a unit picks it up or the human drops it\"\nminting: \"given\"\nfields: \"what: required block\"\nfields: \"why: optional block\"\nfields: \"status: optional line one-of OPEN|PICKED|DROPPED default OPEN\"\nfields: \"dumped: optional line default today never\"\nfields: \"picked_by: optional line\"\nfields: \"reason: optional line\"\nfields: \"note: optional block\"\nmoves: \"add from none to OPEN needs what\"\nmoves: \"pick from OPEN to PICKED needs picked_by\"\nmoves: \"drop from OPEN to DROPPED needs reason\"\nmoves: \"reopen from PICKED|DROPPED to OPEN needs how, why\"\nremove: \"never\"\n_born: \"2026-12-20T08:00:00.000000Z\"\n_changed: \"2026-12-20T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    let decl = Decl::parse(text).expect("idea declaration");
    assert_eq!(decl.emit(), text);
    assert!(decl.remove_never());
    assert_eq!(decl.fields[0].shape, FieldShape::Block);
    assert_eq!(decl.fields[2].one_of, vec!["OPEN", "PICKED", "DROPPED"]);
    assert_eq!(decl.fields[2].default.as_deref(), Some("OPEN"));
    assert!(decl.fields[3].never);
    assert_eq!(decl.moves.len(), 4);

    for bad in [
        "name: \"x: required line\"\n",
        "x: required line\n",
        "x: required nonsense\n",
        "x: required line one-of \n",
        "x: required line default never\n",
        "x: required line one-of a|b default c\n",
        "x: required block one-of a|b\n",
        "x: required line list default a\n",
    ] {
        assert!(DeclField::parse(bad).is_err(), "should refuse {bad:?}");
    }
    assert!(Decl::parse(
        b"module: \"docs\"\nparent: \"\"\nname: \"doc\"\ndescription: \"d\"\nminting: \"weird\"\n"
    )
    .is_err());
    assert!(Decl::parse(b"module: \"docs\"\nparent: \"\"\nname: \"doc\"\ndescription: \"d\"\nminting: \"given\"\nremove: \"sometimes\"\n").is_err());
}
