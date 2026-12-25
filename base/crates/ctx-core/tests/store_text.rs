//! The store text grammar called directly: the declaration lines, the write forms, and the record
//! read emit their kinds and values with no storage and no process.

#![cfg(test)]

use ctx_core::store_text::{
    apply, decl_check, parse, Action, Decl, StoreTextError, StoreTextKind, ERR_SCHEMA_VIOLATION,
};

fn decl_kind(lines: &[&[u8]]) -> StoreTextError {
    match decl_check(lines) {
        Err(e) => e,
        Ok(()) => panic!("expected the declaration line to refuse"),
    }
}

fn decl() -> Decl {
    let lines: [&[u8]; 5] = [
        b"what: required block",
        b"status: optional line one-of OPEN|DONE default OPEN",
        b"tags: optional line list",
        b"note: optional block",
        b"owner: optional line",
    ];
    Decl::parse(&lines).expect("the declaration")
}

fn write_err(decl: &Decl, old: &[u8], actions: &[Action]) -> StoreTextError {
    match apply(decl, old, actions, b"1999-12-31") {
        Err(e) => e,
        Ok(out) => panic!(
            "expected a refusal, got {:?}",
            String::from_utf8_lossy(&out)
        ),
    }
}

// SC-110 [store-r4, store-r1]
// SC-111 [store-r4, store-r1]
#[test]
fn declaration_field_names_and_shapes_refuse_with_their_kinds() {
    let tab = decl_kind(&[b"co\tlour: optional line"]);
    assert_eq!(
        tab.kind,
        StoreTextKind::FieldNameShape {
            field: b"co\tlour".to_vec()
        }
    );
    let newline = decl_kind(&[b"co\nlour: optional line"]);
    assert_eq!(
        newline.kind,
        StoreTextKind::FieldNameShape {
            field: b"co\nlour".to_vec()
        }
    );
    let shape = decl_kind(&[b"x: optional text"]);
    assert_eq!(
        shape.kind,
        StoreTextKind::FieldShape {
            field: b"x".to_vec(),
            word: b"text".to_vec()
        }
    );
    let grammar = decl_kind(&[b"x:optional line"]);
    assert_eq!(
        grammar.kind,
        StoreTextKind::FieldGrammar {
            field: b"x".to_vec()
        }
    );
}

#[test]
fn declaration_lines_refuse_trailing_blank_twice_and_clause_after_one_of() {
    let trailing = decl_kind(&[b"x: optional line "]);
    assert_eq!(
        trailing.kind,
        StoreTextKind::FieldTrailingBlank {
            field: b"x".to_vec()
        }
    );
    let twice = decl_kind(&[b"x: optional line", b"x: required line"]);
    assert_eq!(
        twice.kind,
        StoreTextKind::FieldTwice {
            field: b"x".to_vec()
        }
    );
    assert_eq!(twice.line, 2);
    let clause = decl_kind(&[b"x: optional line one-of A|B list"]);
    assert_eq!(
        clause.kind,
        StoreTextKind::FieldClauseAfterOneOf {
            field: b"x".to_vec(),
            word: b"list".to_vec()
        }
    );
}

// SC-105 [store-r4]
// SC-106 [store-r4]
// SC-120 [store-r4]
#[test]
fn a_block_write_refuses_a_nul_and_the_wrong_shape_kinds() {
    let d = decl();
    let nul = write_err(
        &d,
        b"",
        &[Action::Block(b"what".to_vec(), b"a\0b".to_vec())],
    );
    assert_eq!(
        nul.kind,
        StoreTextKind::FieldBlockNul {
            field: b"what".to_vec()
        }
    );
    let on_line = write_err(&d, b"", &[Action::Block(b"status".to_vec(), b"x".to_vec())]);
    assert_eq!(
        on_line.kind,
        StoreTextKind::FieldLineExpectedBlock {
            field: b"status".to_vec()
        }
    );
    let on_block = write_err(
        &d,
        b"what ::\n  x\n",
        &[Action::Set(b"note".to_vec(), b"a".to_vec())],
    );
    assert_eq!(
        on_block.kind,
        StoreTextKind::FieldBlockExpectedLine {
            field: b"note".to_vec()
        }
    );
    let set_nul = write_err(
        &d,
        b"what ::\n  x\n",
        &[Action::Block(b"note".to_vec(), b"a\0b".to_vec())],
    );
    assert_eq!(
        set_nul.kind,
        StoreTextKind::FieldBlockNul {
            field: b"note".to_vec()
        }
    );
    let not_utf8 = write_err(
        &d,
        b"",
        &[
            Action::Block(b"what".to_vec(), b"x".to_vec()),
            Action::Set(b"status".to_vec(), b"\xff".to_vec()),
        ],
    );
    assert_eq!(
        not_utf8.kind,
        StoreTextKind::FieldValueNotUtf8 {
            field: b"status".to_vec()
        }
    );
}

// SC-112 [store-r4]
// SC-113 [store-r4]
// SC-114 [store-r4]
// SC-123 [store-r4]
// SC-124 [store-r4]
// SC-127 [store-r4]
// SC-129 [store-r4]
// SC-130 [store-r4]
// SC-131 [store-r4]
#[test]
fn a_write_form_refuses_the_field_rule_kinds_with_their_values() {
    let d = decl();
    let added = write_err(
        &d,
        b"",
        &[
            Action::Block(b"what".to_vec(), b"x".to_vec()),
            Action::Add(b"tags".to_vec(), b"a".to_vec()),
            Action::Add(b"tags".to_vec(), b"a".to_vec()),
        ],
    );
    assert_eq!(
        added.kind,
        StoreTextKind::FieldAlreadyHolds {
            field: b"tags".to_vec(),
            value: b"a".to_vec()
        }
    );
    let absent = write_err(
        &d,
        b"",
        &[Action::Set(b"status".to_vec(), b"OPEN".to_vec())],
    );
    assert_eq!(
        absent.kind,
        StoreTextKind::FieldRequiredAbsent {
            field: b"what".to_vec()
        }
    );
    let absent_code = write_err(
        &d,
        b"",
        &[Action::Set(b"status".to_vec(), b"OPEN".to_vec())],
    );
    assert_eq!(absent_code.code, ERR_SCHEMA_VIOLATION);
    let newline = write_err(
        &d,
        b"",
        &[
            Action::Block(b"what".to_vec(), b"x".to_vec()),
            Action::Set(b"status".to_vec(), b"a\nb".to_vec()),
        ],
    );
    assert_eq!(
        newline.kind,
        StoreTextKind::FieldLineNewline {
            field: b"status".to_vec()
        }
    );
    let unset = write_err(&d, b"what ::\n  x\n", &[Action::Unset(b"what".to_vec())]);
    assert_eq!(
        unset.kind,
        StoreTextKind::FieldRequiredUnset {
            field: b"what".to_vec()
        }
    );
    let list_set = write_err(
        &d,
        b"",
        &[
            Action::Block(b"what".to_vec(), b"x".to_vec()),
            Action::Set(b"tags".to_vec(), b"a".to_vec()),
        ],
    );
    assert_eq!(
        list_set.kind,
        StoreTextKind::FieldListSetRefused {
            field: b"tags".to_vec()
        }
    );
    let not_in_set = write_err(
        &d,
        b"",
        &[
            Action::Block(b"what".to_vec(), b"x".to_vec()),
            Action::Set(b"status".to_vec(), b"MAYBE".to_vec()),
        ],
    );
    assert_eq!(
        not_in_set.kind,
        StoreTextKind::FieldValueNotInSet {
            field: b"status".to_vec(),
            value: b"MAYBE".to_vec(),
            set: b"OPEN|DONE".to_vec()
        }
    );
    assert_eq!(not_in_set.code, ERR_SCHEMA_VIOLATION);
    let no_item = write_err(
        &d,
        b"",
        &[
            Action::Block(b"what".to_vec(), b"x".to_vec()),
            Action::Remove(b"tags".to_vec(), b"z".to_vec()),
        ],
    );
    assert_eq!(
        no_item.kind,
        StoreTextKind::FieldHoldsNoItem {
            field: b"tags".to_vec(),
            value: b"z".to_vec()
        }
    );
    let no_item_present = write_err(
        &d,
        b"what ::\n  x\ntags: \"a\"\n",
        &[Action::Remove(b"tags".to_vec(), b"z".to_vec())],
    );
    assert_eq!(
        no_item_present.kind,
        StoreTextKind::FieldHoldsNoItem {
            field: b"tags".to_vec(),
            value: b"z".to_vec()
        }
    );
    let empty = write_err(
        &d,
        b"",
        &[
            Action::Block(b"what".to_vec(), b"x".to_vec()),
            Action::Set(b"status".to_vec(), Vec::new()),
        ],
    );
    assert_eq!(
        empty.kind,
        StoreTextKind::FieldEmptyValue {
            field: b"status".to_vec()
        }
    );
    let unknown = write_err(
        &d,
        b"",
        &[
            Action::Block(b"what".to_vec(), b"x".to_vec()),
            Action::Set(b"colour".to_vec(), b"red".to_vec()),
        ],
    );
    assert_eq!(
        unknown.kind,
        StoreTextKind::FieldNotDeclared {
            field: b"colour".to_vec()
        }
    );
    assert_eq!(unknown.code, ERR_SCHEMA_VIOLATION);
    let single = write_err(
        &d,
        b"",
        &[
            Action::Block(b"what".to_vec(), b"x".to_vec()),
            Action::Add(b"owner".to_vec(), b"me".to_vec()),
        ],
    );
    assert_eq!(
        single.kind,
        StoreTextKind::FieldSingleAddRefused {
            field: b"owner".to_vec()
        }
    );
    let malformed_action = write_err(&d, b"", &[Action::Set(Vec::new(), b"x".to_vec())]);
    assert_eq!(
        malformed_action.kind,
        StoreTextKind::ActionMalformed { line: 1 }
    );
    let malformed_record = write_err(&d, b"loose\n", &[]);
    assert_eq!(
        malformed_record.kind,
        StoreTextKind::RecordMalformed { line: 1 }
    );
    let doubled = decl_kind(&[b"x: optional  line"]);
    assert_eq!(
        doubled.kind,
        StoreTextKind::FieldDoubledBlank {
            field: b"x".to_vec()
        }
    );
    let block_cr = write_err(
        &d,
        b"",
        &[Action::Block(b"what".to_vec(), b"x\ry".to_vec())],
    );
    assert_eq!(
        block_cr.kind,
        StoreTextKind::FieldBlockCarriage {
            field: b"what".to_vec()
        }
    );
}

// SC-79 [store-r2]
#[test]
fn record_json_marks_declared_list_fields_and_ref_as_lists() {
    let rec = parse(
        b"what ::\n  body\nstatus: \"OPEN\"\ntags: \"a\"\ntags: \"b\"\nref: \"file#./README.md\"\n",
    )
    .expect("the record");
    let lists = vec![b"tags".to_vec(), b"ref".to_vec()];
    assert_eq!(
        String::from_utf8(rec.json(&lists)).expect("utf8 json"),
        "{\"what\":\"body\",\"status\":\"OPEN\",\"tags\":[\"a\",\"b\"],\"ref\":[\"file#./README.md\"]}"
    );
    let none: Vec<Vec<u8>> = Vec::new();
    let single =
        parse(b"status: \"OPEN\"\ntags: \"a\"\nref: \"file#./README.md\"\n").expect("the record");
    assert_eq!(
        String::from_utf8(single.json(&none)).expect("utf8 json"),
        "{\"status\":\"OPEN\",\"tags\":\"a\",\"ref\":\"file#./README.md\"}"
    );
}

// SC-76 [store-r2]
// SC-77 [store-r2]
// SC-145 [the-engine-r-m2xwe]
#[test]
fn a_declaration_of_crlf_lines_reads_as_its_lf_twin_and_writes_lf() {
    let lf = b"description: \"items\"\nminting: \"given\"\nfields: \"what: required line\"\n";
    let crlf =
        b"description: \"items\"\r\nminting: \"given\"\r\nfields: \"what: required line\"\r\n";
    let from_lf = parse(lf).expect("the LF declaration reads");
    let from_crlf = parse(crlf).expect("the CRLF declaration reads");
    assert_eq!(from_crlf, from_lf);
    let emitted = from_crlf.emit(&[]);
    assert_eq!(emitted, lf);
    assert!(!emitted.contains(&b'\r'));
    let composed = ctx_core::store_text::compose(crlf, b"");
    assert_eq!(composed, lf);
    assert!(!composed.contains(&b'\r'));
}

#[test]
fn a_block_body_keeps_leading_blank_and_empty_lines_as_stored() {
    let rec = parse(b"what ::\n  \n  x\n").expect("the record");
    assert_eq!(rec.value(b"what"), b"\nx".to_vec());
    assert_eq!(rec.emit(&[]), b"what ::\n  \n  x\n");
    let empty = parse(b"what ::\n").expect("the record");
    assert_eq!(empty.value(b"what"), Vec::new());
    assert_eq!(empty.emit(&[]), b"what ::\n");
}

#[test]
fn record_grammar_admits_only_the_four_mechanical_names_with_a_leading_underscore() {
    let rec = parse(
        b"_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    )
    .expect("the four mechanical names read");
    assert_eq!(rec.value(b"_born"), b"2026-12-25T09:00:00.000001Z".to_vec());
    assert_eq!(rec.value(b"_change"), b"not_said".to_vec());
    assert_eq!(rec.value(b"_version"), b"1".to_vec());
    assert_eq!(
        rec.value(b"_changed"),
        b"2026-12-25T09:00:00.000001Z".to_vec()
    );
    for bad in [
        b"_other: \"x\"\n".as_slice(),
        b"_bornx: \"x\"\n",
        b"_: \"x\"\n",
        b"_Born: \"x\"\n",
    ] {
        assert_eq!(
            parse(bad)
                .expect_err("an underscore name outside the four refuses")
                .kind,
            StoreTextKind::RecordMalformed { line: 1 }
        );
    }
    assert_eq!(
        parse(b"_other ::\n  x\n")
            .expect_err("a block underscore name outside the four refuses")
            .kind,
        StoreTextKind::RecordMalformed { line: 1 }
    );
    // the four are admitted as block fields too, and today's lowercase rule keeps inner underscores
    let block = parse(b"_change ::\n  note\n").expect("a mechanical block name reads");
    assert_eq!(block.value(b"_change"), b"note".to_vec());
    let inner = parse(b"a_b: \"x\"\n").expect("an inner underscore still reads");
    assert_eq!(inner.value(b"a_b"), b"x".to_vec());
}

#[test]
fn declaration_field_names_still_refuse_the_four_mechanical_names() {
    for name in [
        b"_born".as_slice(),
        b"_changed".as_slice(),
        b"_change".as_slice(),
        b"_version".as_slice(),
    ] {
        let line = [name, b": optional line"].concat();
        assert_eq!(
            decl_kind(&[&line]).kind,
            StoreTextKind::FieldNameShape {
                field: name.to_vec()
            }
        );
    }
}

use ctx_core::contract::ERR_INVALID_TRANSITION;
use ctx_core::record_write::mechanical::Change;
use ctx_core::store_text::{apply_with, removal_check, ChangeFacts};

fn has(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

fn idea_decl() -> Decl {
    let fields: [&[u8]; 5] = [
        b"what: required block",
        b"status: optional line one-of OPEN|PICKED|DROPPED default OPEN",
        b"dumped: optional line default today never",
        b"picked_by: optional line",
        b"reason: optional line",
    ];
    let moves: [&[u8]; 4] = [
        b"add from none to OPEN needs what",
        b"pick from OPEN to PICKED needs picked_by",
        b"drop from OPEN to DROPPED needs reason",
        b"reopen from PICKED|DROPPED to OPEN needs how, why",
    ];
    Decl::parse_declaration(&fields, &moves, Some(b"never"))
        .expect("the idea declaration")
        .with_container(b"idea")
}

const IDEA_OPEN: &[u8] = b"what ::\n  an idea\nstatus: \"OPEN\"\ndumped: \"2026-12-20\"\n";
const IDEA_PICKED: &[u8] =
    b"what ::\n  an idea\nstatus: \"PICKED\"\ndumped: \"2026-12-20\"\npicked_by: \"u1\"\n";

#[test]
fn declaration_accepts_a_trailing_never_after_default_and_one_of() {
    let lines: [&[u8]; 3] = [
        b"dumped: optional line default today never",
        b"status: optional line one-of A|B default A never",
        b"name: required line never",
    ];
    assert!(decl_check(&lines).is_ok());
    let d = Decl::parse(&lines).expect("declaration with never clauses");
    let dumped = d.field(b"dumped").expect("dumped");
    assert!(dumped.never);
    assert_eq!(dumped.default.as_deref(), Some(&b"today"[..]));
    let status = d.field(b"status").expect("status");
    assert!(status.never);
    assert_eq!(
        status.oneof,
        Some((vec![b"A".to_vec(), b"B".to_vec()], b"A|B".to_vec()))
    );
    assert!(d.field(b"name").expect("name").never);
    assert!(d.field(b"name").expect("name").required);
    assert_eq!(
        decl_kind(&[b"x: optional line never extra"]).kind,
        StoreTextKind::FieldUnknownClause {
            field: b"x".to_vec(),
            rest: b"never extra".to_vec()
        }
    );
}

#[test]
fn move_lines_check_their_grammar() {
    let moves: [&[u8]; 6] = [
        b"add from none to OPEN needs what",
        b"turn to from waiting to in_hand",
        b"reopen from PICKED|DROPPED to OPEN needs how, why",
        b"conclude from in_hand|waiting to concluded needs outcome",
        b"begin from none to in_hand|waiting needs objective",
        b"close from active to closed needs outcome",
    ];
    ctx_core::store_text::moves_check(&moves).expect("valid moves");
    for bad in [
        b"add OPEN needs what".as_slice(),
        b"add from to OPEN",
        b"add from none|OPEN to OPEN",
        b"add from OPEN to none",
        b"add from OPEN to PICKED needs ",
        b"add from OPEN to PICKED needs how,",
        b"add from OPEN to PICKED needs 2bad",
        b"from OPEN to PICKED needs a",
    ] {
        assert_eq!(
            ctx_core::store_text::moves_check(&[bad]).unwrap_err().kind,
            StoreTextKind::MoveGrammar { line: 1 },
            "{:?}",
            String::from_utf8_lossy(bad)
        );
    }
}

#[test]
fn a_never_field_differing_refuses() {
    let d = idea_decl();
    let e = apply(
        &d,
        IDEA_OPEN,
        &[Action::Set(b"dumped".to_vec(), b"2026-12-21".to_vec())],
        b"2026-12-21",
    )
    .unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::NeverFieldChanged {
            field: b"dumped".to_vec(),
            container: b"idea".to_vec()
        }
    );
    assert_eq!(e.code, ERR_SCHEMA_VIOLATION);
    // an unmarked field still changes in place
    let out = apply(
        &d,
        IDEA_OPEN,
        &[Action::Block(b"what".to_vec(), b"renamed".to_vec())],
        b"2026-12-21",
    )
    .expect("what changes");
    assert!(has(&out, b"what ::\n  renamed\n"));
}

#[test]
fn a_status_changes_only_along_a_listed_move() {
    let d = idea_decl();
    // unlisted move from PICKED to DROPPED
    let e = apply(
        &d,
        IDEA_PICKED,
        &[
            Action::Set(b"status".to_vec(), b"DROPPED".to_vec()),
            Action::Set(b"reason".to_vec(), b"let go".to_vec()),
        ],
        b"",
    )
    .expect_err("no move lists PICKED to DROPPED");
    assert_eq!(
        e.kind,
        StoreTextKind::MoveRefused {
            from: b"PICKED".to_vec(),
            to: b"DROPPED".to_vec(),
            container: b"idea".to_vec()
        }
    );
    assert_eq!(e.code, ERR_INVALID_TRANSITION);
    // a listed create move passes when its needed field is present
    let born = apply(
        &d,
        b"",
        &[Action::Block(b"what".to_vec(), b"an idea".to_vec())],
        b"2026-12-20",
    )
    .expect("the create move add from none to OPEN holds");
    assert!(has(&born, b"status: \"OPEN\""));
    // a creation with a status no creating move names refuses
    let e = apply(
        &d,
        b"",
        &[
            Action::Block(b"what".to_vec(), b"an idea".to_vec()),
            Action::Set(b"status".to_vec(), b"PICKED".to_vec()),
            Action::Set(b"picked_by".to_vec(), b"u1".to_vec()),
        ],
        b"2026-12-20",
    )
    .expect_err("no creating move names PICKED");
    assert_eq!(
        e.kind,
        StoreTextKind::MoveRefused {
            from: b"none".to_vec(),
            to: b"PICKED".to_vec(),
            container: b"idea".to_vec()
        }
    );
}

#[test]
fn a_listed_move_missing_a_needed_field_refuses() {
    let d = idea_decl();
    let e = apply(
        &d,
        IDEA_OPEN,
        &[Action::Set(b"status".to_vec(), b"PICKED".to_vec())],
        b"",
    )
    .unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::MoveNeedsField {
            move_name: b"pick".to_vec(),
            field: b"picked_by".to_vec()
        }
    );
    assert_eq!(e.code, ERR_INVALID_TRANSITION);
    let ok = apply(
        &d,
        IDEA_OPEN,
        &[
            Action::Set(b"status".to_vec(), b"PICKED".to_vec()),
            Action::Set(b"picked_by".to_vec(), b"u1".to_vec()),
        ],
        b"",
    )
    .expect("pick with picked_by passes");
    assert!(has(&ok, b"status: \"PICKED\""));
}

#[test]
fn a_move_needing_update_facts_checks_how_and_why() {
    let d = idea_decl();
    let actions = [Action::Set(b"status".to_vec(), b"OPEN".to_vec())];
    // PICKED -> OPEN is the reopen move needing how and why
    let e = apply_with(
        &d,
        IDEA_PICKED,
        &actions,
        b"",
        ChangeFacts {
            how: None,
            why: None,
        },
    )
    .unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::MoveNeedsField {
            move_name: b"reopen".to_vec(),
            field: b"how".to_vec()
        }
    );
    let e = apply_with(
        &d,
        IDEA_PICKED,
        &actions,
        b"",
        ChangeFacts {
            how: Some(Change::Changed),
            why: None,
        },
    )
    .unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::MoveNeedsField {
            move_name: b"reopen".to_vec(),
            field: b"why".to_vec()
        }
    );
    let e = apply_with(
        &d,
        IDEA_PICKED,
        &actions,
        b"",
        ChangeFacts {
            how: None,
            why: Some(b"picked by mistake"),
        },
    )
    .unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::MoveNeedsField {
            move_name: b"reopen".to_vec(),
            field: b"how".to_vec()
        }
    );
    let out = apply_with(
        &d,
        IDEA_PICKED,
        &actions,
        b"",
        ChangeFacts {
            how: Some(Change::Wrong),
            why: Some(b"picked by mistake"),
        },
    )
    .expect("reopen with how and why passes");
    assert!(has(&out, b"status: \"OPEN\""));
}

#[test]
fn a_kind_that_never_removes_refuses_removal() {
    let d = idea_decl();
    let e = removal_check(&d, b"idea").unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::KindNeverRemoved {
            container: b"idea".to_vec()
        }
    );
    assert_eq!(e.code, ERR_INVALID_TRANSITION);
    let allows = Decl::parse(&[b"what: required line"]).expect("no remove line");
    assert!(removal_check(&allows, b"memo").is_ok());
}

#[test]
fn an_undeclared_field_in_a_named_container_refuses_with_the_container() {
    let d = idea_decl();
    let e = apply(
        &d,
        IDEA_OPEN,
        &[Action::Set(b"colour".to_vec(), b"red".to_vec())],
        b"",
    )
    .unwrap_err();
    assert_eq!(
        e.kind,
        StoreTextKind::FieldNotDeclaredInContainer {
            field: b"colour".to_vec(),
            container: b"idea".to_vec()
        }
    );
    assert_eq!(e.code, ERR_SCHEMA_VIOLATION);
}
