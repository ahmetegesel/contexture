//! The reference check's decision called with data: the compressed view form, the retired
//! spellings' suggestions, the full address shape, and the walk of each distinct target's
//! existence, each kind and its values, with a fixed label and unit and no storage or process.

#![cfg(test)]

use ctx_core::contract::{
    AddressOutcome, Ask, Code, Data, Decision, Function, Lacked, Plan, Ref, RefAnswer, Refusal,
    RefusalKind, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
};
use ctx_core::refs::{decide_ref_check, suggestion_value, RefCheck};

const RECORD: &[u8] = b"record";
const E3: &[u8] = b"e3-unit";
const CV: &[u8] = b"cv-unit";

fn check(label: &[u8], unit: &[u8], values: &[&[u8]]) -> RefCheck {
    RefCheck {
        label: label.to_vec(),
        unit: unit.to_vec(),
        values: values.iter().map(|v| v.to_vec()).collect(),
        shape: true,
        walk: false,
    }
}

fn walk_check(label: &[u8], unit: &[u8], values: &[&[u8]]) -> RefCheck {
    RefCheck {
        shape: false,
        walk: true,
        ..check(label, unit, values)
    }
}

fn refused(d: Decision) -> Refusal {
    match d {
        Decision::Refused(r) => *r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn planned(d: Decision) -> Plan {
    match d {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    }
}

fn not_ours(tokens: &[&[u8]]) -> Data {
    let mut d = Data::new();
    for token in tokens {
        d.add(Ask::RefFull {
            value: token.to_vec(),
            answer: RefAnswer::NotOurs,
        });
    }
    d
}

fn answered(token: &[u8], answer: RefAnswer) -> Data {
    let mut d = Data::new();
    d.add(Ask::RefFull {
        value: token.to_vec(),
        answer,
    });
    d
}

fn assert_kind(r: Refusal, function: Function, code: Code, kind: RefusalKind) {
    assert_eq!(r.function, function);
    assert_eq!(r.code, code);
    assert_eq!(r.kind, kind);
}

fn shape_refusal(label: &[u8], value: &[u8]) -> Refusal {
    let job = check(label, E3, &[value]);
    refused(decide_ref_check(&job, &not_ours(&[value])))
}

fn assert_suggested(label: &[u8], unit: &[u8], value: &[u8], full: &[u8]) {
    let job = check(label, unit, &[value]);
    let token = suggestion_value(value);
    let r = refused(decide_ref_check(&job, &answered(token, RefAnswer::NotOurs)));
    assert_kind(
        r,
        Function::RefCheck,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefSuggested {
            label: label.to_vec(),
            value: value.to_vec(),
            full: full.to_vec(),
        },
    );
}

fn assert_path_refusals(label: &[u8], unit: &[u8], full: &[u8]) {
    let job = check(label, unit, &[b"journal#x"]);
    let r = refused(decide_ref_check(&job, &not_ours(&[b"journal#x"])));
    assert_kind(
        r,
        Function::RefCheck,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefSuggested {
            label: label.to_vec(),
            value: b"journal#x".to_vec(),
            full: full.to_vec(),
        },
    );
    let job = check(label, unit, &[b"bareword"]);
    let r = refused(decide_ref_check(&job, &not_ours(&[b"bareword"])));
    assert_kind(
        r,
        Function::RefCheck,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefCheckShape {
            label: label.to_vec(),
            value: b"bareword".to_vec(),
        },
    );
}

#[test]
fn refs_check_refuses_the_compressed_view_form_with_its_kind_and_values() {
    let job = RefCheck {
        label: b"refs-to".to_vec(),
        unit: b"u-a".to_vec(),
        values: vec![b"~/entry/x".to_vec()],
        shape: true,
        walk: false,
    };
    let data = Data::new();
    match decide_ref_check(&job, &data) {
        Decision::Refused(r) => {
            assert_eq!(r.function, Function::RefCheck);
            assert_eq!(r.code, ERR_INVALID_ARGUMENT);
            assert_eq!(
                r.kind,
                RefusalKind::RefCompressed {
                    label: b"refs-to".to_vec(),
                    value: b"~/entry/x".to_vec(),
                    unit: b"u-a".to_vec(),
                    rest: b"entry/x".to_vec(),
                }
            );
        }
        other => panic!("expected the compressed refusal, read {other:?}"),
    }
    assert!(
        data.asks().is_empty(),
        "the compressed refusal asks the owner nothing"
    );
}

// RC-16 [the-record-r18]
#[test]
fn a_quoted_base_path_token_is_suggested_by_its_unquoted_spelling() {
    let value = b"\"base/x.sh\"";
    assert_eq!(suggestion_value(value), b"base/x.sh");
    let job = check(RECORD, CV, &[value]);
    let data = answered(b"base/x.sh", RefAnswer::NotOurs);
    let r = refused(decide_ref_check(&job, &data));
    assert_kind(
        r,
        Function::RefCheck,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefSuggested {
            label: RECORD.to_vec(),
            value: value.to_vec(),
            full: b"file#base/x.sh".to_vec(),
        },
    );
}

// RC-17 [the-record-r18]
#[test]
fn a_quoted_retired_lane_token_is_suggested_by_its_unquoted_spelling() {
    let value = b"\"lane#l1/recipe\"";
    assert_eq!(suggestion_value(value), b"lane#l1/recipe");
    let job = check(RECORD, CV, &[value]);
    let data = answered(b"lane#l1/recipe", RefAnswer::NotOurs);
    let r = refused(decide_ref_check(&job, &data));
    assert_kind(
        r,
        Function::RefCheck,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefSuggested {
            label: RECORD.to_vec(),
            value: value.to_vec(),
            full: b"unit#cv-unit/lane/l1/recipe".to_vec(),
        },
    );
}

// RC-18 [the-record-r18]
#[test]
fn a_quoted_legend_token_is_refused_as_the_compressed_view_form_with_its_rest() {
    let value = b"\"~/entry/2026-11-14-a1\"";
    let job = check(RECORD, CV, &[value]);
    let data = Data::new();
    let r = refused(decide_ref_check(&job, &data));
    assert_kind(
        r,
        Function::RefCheck,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefCompressed {
            label: RECORD.to_vec(),
            value: value.to_vec(),
            unit: CV.to_vec(),
            rest: b"entry/2026-11-14-a1".to_vec(),
        },
    );
    assert!(data.asks().is_empty());
}

// RC-19 [the-record-r18]
#[test]
fn the_legend_entry_token_is_refused_as_the_compressed_view_form() {
    let value = b"~/entry/2026-11-14-a1";
    let job = check(RECORD, CV, &[value]);
    let data = Data::new();
    let r = refused(decide_ref_check(&job, &data));
    assert_kind(
        r,
        Function::RefCheck,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefCompressed {
            label: RECORD.to_vec(),
            value: value.to_vec(),
            unit: CV.to_vec(),
            rest: b"entry/2026-11-14-a1".to_vec(),
        },
    );
    assert!(data.asks().is_empty());
}

// RC-20 [the-record-r18]
#[test]
fn the_legend_lane_recipe_token_is_refused_as_the_compressed_view_form() {
    let value = b"~/lane/l1/recipe";
    let job = check(RECORD, CV, &[value]);
    let data = Data::new();
    let r = refused(decide_ref_check(&job, &data));
    assert_kind(
        r,
        Function::RefCheck,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefCompressed {
            label: RECORD.to_vec(),
            value: value.to_vec(),
            unit: CV.to_vec(),
            rest: b"lane/l1/recipe".to_vec(),
        },
    );
    assert!(data.asks().is_empty());
}

// RC-21 [the-record-r18]
#[test]
fn the_legend_task_token_is_refused_as_the_compressed_view_form() {
    let value = b"~/task/t1";
    let job = check(RECORD, CV, &[value]);
    let data = Data::new();
    let r = refused(decide_ref_check(&job, &data));
    assert_kind(
        r,
        Function::RefCheck,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefCompressed {
            label: RECORD.to_vec(),
            value: value.to_vec(),
            unit: CV.to_vec(),
            rest: b"task/t1".to_vec(),
        },
    );
    assert!(data.asks().is_empty());
}

// RC-22 [the-record-r18]
#[test]
fn an_empty_value_is_refused_by_the_full_address_shape_check() {
    let r = shape_refusal(RECORD, b"");
    assert_kind(
        r,
        Function::RefCheck,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefCheckShape {
            label: RECORD.to_vec(),
            value: b"".to_vec(),
        },
    );
}

// RC-23 [the-record-r18]
#[test]
fn a_hash_only_owner_is_refused_by_the_full_address_shape_check() {
    let r = shape_refusal(RECORD, b"#slug");
    assert_kind(
        r,
        Function::RefCheck,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefCheckShape {
            label: RECORD.to_vec(),
            value: b"#slug".to_vec(),
        },
    );
}

// RC-24 [the-record-r18]
#[test]
fn the_at_owner_value_is_suggested_as_a_file_address_never_the_compressed_form() {
    let value = b"@e3/entry/x";
    let job = check(RECORD, E3, &[value]);
    let data = not_ours(&[value]);
    let r = refused(decide_ref_check(&job, &data));
    assert_kind(
        r,
        Function::RefCheck,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefSuggested {
            label: RECORD.to_vec(),
            value: value.to_vec(),
            full: b"file#@e3/entry/x".to_vec(),
        },
    );
}

// RC-25 [the-record-r18]
#[test]
fn an_uppercase_owner_is_refused_by_the_full_address_shape_check() {
    let r = shape_refusal(RECORD, b"Owner#x");
    assert_kind(
        r,
        Function::RefCheck,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefCheckShape {
            label: RECORD.to_vec(),
            value: b"Owner#x".to_vec(),
        },
    );
}

// RC-26 [the-record-r18]
#[test]
fn the_uppercase_lane_owner_value_is_suggested_as_a_file_address_never_the_compressed_form() {
    let value = b"U/entry/x";
    let job = check(RECORD, E3, &[value]);
    let data = not_ours(&[value]);
    let r = refused(decide_ref_check(&job, &data));
    assert_kind(
        r,
        Function::RefCheck,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefSuggested {
            label: RECORD.to_vec(),
            value: value.to_vec(),
            full: b"file#U/entry/x".to_vec(),
        },
    );
}

// RC-27 [the-record-r18]
#[test]
fn a_retired_owner_with_a_word_is_refused_by_the_full_address_shape_check() {
    let r = shape_refusal(RECORD, b"journal x");
    assert_kind(
        r,
        Function::RefCheck,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefCheckShape {
            label: RECORD.to_vec(),
            value: b"journal x".to_vec(),
        },
    );
}

// RC-28 [the-record-r9, the-record-r18]
#[test]
fn finding_add_refuses_a_retired_short_form_and_a_malformed_value() {
    assert_path_refusals(b"finding", E3, b"unit#e3-unit/entry/x");
}

// RC-29 [the-record-r9, the-record-r18]
#[test]
fn finding_supersede_refuses_a_retired_short_form_and_a_malformed_value() {
    assert_path_refusals(b"finding", E3, b"unit#e3-unit/entry/x");
}

// RC-30 [the-record-r9, the-record-r18]
#[test]
fn finding_update_refuses_a_retired_short_form_and_a_malformed_value() {
    assert_path_refusals(b"finding", E3, b"unit#e3-unit/entry/x");
}

// RC-31 [the-record-r9, the-record-r18]
#[test]
fn lane_create_refuses_a_retired_short_form_and_a_malformed_value() {
    assert_path_refusals(b"lane create", E3, b"unit#e3-unit/entry/x");
}

// RC-32 [the-record-r9, the-record-r18]
#[test]
fn lane_record_refuses_a_retired_short_form_and_a_malformed_value() {
    assert_path_refusals(b"lane record", E3, b"unit#e3-unit/entry/x");
}

// RC-33 [the-record-r9, the-record-r18]
#[test]
fn record_refuses_a_retired_short_form_and_a_malformed_value() {
    assert_path_refusals(RECORD, E3, b"unit#e3-unit/entry/x");
}

// RC-34 [the-record-r9, the-record-r18]
#[test]
fn task_add_refuses_a_retired_short_form_and_a_malformed_value() {
    assert_path_refusals(b"task add", E3, b"unit#e3-unit/entry/x");
}

// RC-35 [the-record-r9, the-record-r18]
#[test]
fn task_update_refuses_a_retired_short_form_and_a_malformed_value() {
    assert_path_refusals(b"task update", E3, b"unit#e3-unit/entry/x");
}

// RC-39 [the-record-r18]
#[test]
fn a_control_byte_in_a_ref_is_refused_by_the_full_address_shape_check() {
    let value = b"unit#u/entry/x\x0cy";
    let r = shape_refusal(RECORD, value);
    assert_kind(
        r,
        Function::RefCheck,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefCheckShape {
            label: RECORD.to_vec(),
            value: value.to_vec(),
        },
    );
}

#[test]
fn whitespace_controls_and_quotes_are_refused_by_the_full_address_shape_check() {
    for value in [
        &b"unit#u/entry/x y"[..],
        b"unit#u/entry/x\ty",
        b"unit#u/entry/x\"y",
        b"unit#u/entry/x\xc2\xa0y",
        b"a b#c",
    ] {
        let r = shape_refusal(RECORD, value);
        assert_kind(
            r,
            Function::RefCheck,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RefCheckShape {
                label: RECORD.to_vec(),
                value: value.to_vec(),
            },
        );
    }
}

// RC-40 [the-record-r-hxgfj]
#[test]
fn each_distinct_owner_is_asked_once_and_all_owners_are_asked_before_the_refusal() {
    let job = walk_check(
        RECORD,
        b"<unit>",
        &[b"unit#u/task/t", b"quiet#x", b"unit#u/task/t", b"quiet#x"],
    );
    let mut d = Data::new();
    let mut asked: Vec<Vec<u8>> = Vec::new();
    loop {
        match decide_ref_check(&job, &d) {
            Decision::Lacked(Lacked::Address { address }) => {
                let bytes = address.as_bytes().to_vec();
                asked.push(bytes.clone());
                let outcome = if bytes == b"unit#u/task/t" {
                    AddressOutcome::Seen
                } else {
                    AddressOutcome::NoGetVerb
                };
                d.add(Ask::Address {
                    address,
                    answer: Ok(outcome),
                });
            }
            other => {
                assert_eq!(
                    asked,
                    vec![b"unit#u/task/t".to_vec(), b"quiet#x".to_vec()],
                    "each distinct address is asked once in first-occurrence order"
                );
                let r = refused(other);
                assert_kind(
                    r,
                    Function::RefCheck,
                    ERR_ENTITY_NOT_FOUND,
                    RefusalKind::RefCheckOwnerNoGetVerb {
                        label: RECORD.to_vec(),
                        reference: b"quiet#x".to_vec(),
                        owner: b"quiet".to_vec(),
                    },
                );
                break;
            }
        }
    }
}

#[test]
fn every_address_is_asked_before_a_refusal_is_chosen_in_value_order() {
    let job = walk_check(RECORD, b"<unit>", &[b"unit#u/task/missing", b"quiet#x"]);
    let mut d = Data::new();
    let first = match decide_ref_check(&job, &d) {
        Decision::Lacked(Lacked::Address { address }) => address,
        other => panic!("expected the first address lack, got {other:?}"),
    };
    assert_eq!(first.as_bytes(), b"unit#u/task/missing");
    d.add(Ask::Address {
        address: first,
        answer: Ok(AddressOutcome::Missing),
    });
    let second = match decide_ref_check(&job, &d) {
        Decision::Lacked(Lacked::Address { address }) => address,
        other => panic!("expected the second address lack, got {other:?}"),
    };
    assert_eq!(second.as_bytes(), b"quiet#x");
    d.add(Ask::Address {
        address: second,
        answer: Ok(AddressOutcome::Seen),
    });
    let r = refused(decide_ref_check(&job, &d));
    assert_kind(
        r,
        Function::RefCheck,
        ERR_ENTITY_NOT_FOUND,
        RefusalKind::RefCheckMissing {
            label: RECORD.to_vec(),
            reference: b"unit#u/task/missing".to_vec(),
        },
    );
}

// RC-42 [the-record-r9]
// RC-43 [the-record-r9]
// RC-48 [the-record-r9]
// RC-49 [the-record-r9]
// RC-50 [the-record-r9]
// RC-51 [the-record-r9]
// RC-52 [the-record-r9]
// RC-53 [the-record-r9]
#[test]
fn a_missing_walk_target_refuses_as_ref_check_missing_with_its_own_values() {
    for value in [
        &b"docs#workspace/the-record/the-record-r999"[..],
        b"file#no/such/file.sh",
        b"store#--help",
        b"store#notes/n9",
        b"unit#--help",
        b"unit#-e3-unit/task/e3-task",
        b"unit#e3-unit/entry/2026-09-27-nope",
        b"unit#e3-unit/lane/e3-lane/report/NOPE",
    ] {
        let job = walk_check(RECORD, b"<unit>", &[value]);
        let mut d = Data::new();
        d.add(Ask::Address {
            address: Ref::new(value).expect("a full address"),
            answer: Ok(AddressOutcome::Missing),
        });
        let r = refused(decide_ref_check(&job, &d));
        assert_kind(
            r,
            Function::RefCheck,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::RefCheckMissing {
                label: RECORD.to_vec(),
                reference: value.to_vec(),
            },
        );
    }
}

// RC-41 [the-record-r9]
// RC-44 [the-record-r9]
// RC-45 [the-record-r9]
#[test]
fn an_uninstalled_owner_refuses_as_ref_check_owner_not_installed() {
    for (value, owner) in [
        (&b"compose#x"[..], &b"compose"[..]),
        (b"lane-owner#x", b"lane-owner"),
        (b"memos#x/y", b"memos"),
    ] {
        let job = walk_check(RECORD, b"<unit>", &[value]);
        let mut d = Data::new();
        d.add(Ask::Address {
            address: Ref::new(value).expect("a full address"),
            answer: Ok(AddressOutcome::NoSuchOwner),
        });
        let r = refused(decide_ref_check(&job, &d));
        assert_kind(
            r,
            Function::RefCheck,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::RefCheckOwnerNotInstalled {
                label: RECORD.to_vec(),
                reference: value.to_vec(),
                owner: owner.to_vec(),
            },
        );
    }
}

// RC-46 [the-record-r9]
// RC-47 [the-record-r9]
#[test]
fn an_owner_without_a_get_verb_refuses_as_ref_check_owner_no_get_verb() {
    for (value, owner) in [(&b"rhythm#x"[..], &b"rhythm"[..]), (b"run#x", b"run")] {
        let job = walk_check(RECORD, b"<unit>", &[value]);
        let mut d = Data::new();
        d.add(Ask::Address {
            address: Ref::new(value).expect("a full address"),
            answer: Ok(AddressOutcome::NoGetVerb),
        });
        let r = refused(decide_ref_check(&job, &d));
        assert_kind(
            r,
            Function::RefCheck,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::RefCheckOwnerNoGetVerb {
                label: RECORD.to_vec(),
                reference: value.to_vec(),
                owner: owner.to_vec(),
            },
        );
    }
}

#[test]
fn suggestion_value_drops_the_quotes_and_one_trailing_colon() {
    assert_eq!(suggestion_value(b"\"base/x.sh\""), b"base/x.sh");
    assert_eq!(suggestion_value(b"journal#j1:"), b"journal#j1");
    assert_eq!(suggestion_value(b"journal#j1::"), b"journal#j1::");
    assert_eq!(suggestion_value(b"::"), b"::");
    assert_eq!(suggestion_value(b"\""), b"\"");
    assert_eq!(suggestion_value(b"\"journal#j1:\""), b"journal#j1");
    assert_eq!(suggestion_value(b"plain"), b"plain");
}

#[test]
fn the_owner_question_reads_the_token_without_its_trailing_colon_and_the_suggestion_names_the_file()
{
    let value = b"docs/workspace/the-record.md:";
    let job = check(RECORD, E3, &[value]);
    let data = answered(b"docs/workspace/the-record.md", RefAnswer::NotOurs);
    match data.asks() {
        [Ask::RefFull { value: asked, .. }] => {
            assert_eq!(asked.as_slice(), b"docs/workspace/the-record.md")
        }
        other => panic!("expected the colon-less token's question, got {other:?}"),
    }
    let r = refused(decide_ref_check(&job, &data));
    assert_kind(
        r,
        Function::RefCheck,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefSuggested {
            label: RECORD.to_vec(),
            value: value.to_vec(),
            full: b"file#docs/workspace/the-record.md".to_vec(),
        },
    );
}

// RC-55 [the-record-r18]
// RC-56 [the-record-r18]
// RC-58 [the-record-r18]
// RC-60 [the-record-r18]
// RC-62 [the-record-r18]
// RC-63 [the-record-r18]
// RC-64 [the-record-r18]
// RC-65 [the-record-r18]
// RC-66 [the-record-r18]
// RC-67 [the-record-r18]
// RC-68 [the-record-r18]
#[test]
fn the_docs_old_spellings_are_suggested_by_the_owners_full_address() {
    let header = &b"docs#workspace/the-record/header"[..];
    for (value, token, full) in [
        (
            &b"\"docs/workspace/the-record.md\""[..],
            &b"docs/workspace/the-record.md"[..],
            header,
        ),
        (
            b"./docs/workspace/the-record.md",
            b"./docs/workspace/the-record.md",
            header,
        ),
        (
            b"docs/workspace/nope.md",
            b"docs/workspace/nope.md",
            &b"docs#workspace/nope/header"[..],
        ),
        (
            b"docs/workspace/the-record.md",
            b"docs/workspace/the-record.md",
            header,
        ),
        (
            b"docs/workspace/the-record.md#a_b-c.d",
            b"docs/workspace/the-record.md#a_b-c.d",
            &b"docs#workspace/the-record/a_b-c.d"[..],
        ),
        (
            b"docs/workspace/the-record.md#head",
            b"docs/workspace/the-record.md#head",
            &b"docs#workspace/the-record/head"[..],
        ),
        (
            b"docs/workspace/the-record.md:3",
            b"docs/workspace/the-record.md:3",
            header,
        ),
        (
            b"docs/workspace/the-record.md:3,4",
            b"docs/workspace/the-record.md:3,4",
            header,
        ),
        (
            b"docs/workspace/the-record.md:3/4",
            b"docs/workspace/the-record.md:3/4",
            header,
        ),
        (
            b"docs/workspace/the-record.md:3x",
            b"docs/workspace/the-record.md:3x",
            header,
        ),
        (
            b"docs/workspace/the-record.md:3zz",
            b"docs/workspace/the-record.md:3zz",
            header,
        ),
    ] {
        let job = check(RECORD, E3, &[value]);
        let data = answered(token, RefAnswer::Full(full.to_vec()));
        let r = refused(decide_ref_check(&job, &data));
        assert_kind(
            r,
            Function::RefCheck,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RefSuggested {
                label: RECORD.to_vec(),
                value: value.to_vec(),
                full: full.to_vec(),
            },
        );
    }
}

// RC-54 [the-record-r18]
// RC-57 [the-record-r18]
// RC-59 [the-record-r18]
// RC-61 [the-record-r18]
// RC-69 [the-record-r18]
// RC-70 [the-record-r18]
// RC-71 [the-record-r18]
#[test]
fn a_docs_path_the_owner_does_not_spell_is_suggested_as_a_file_address() {
    for (value, full) in [
        (
            &b"docs/workspace/the-record.md"[..],
            &b"file#docs/workspace/the-record.md"[..],
        ),
        (
            b"docs/other/the-record.md",
            b"file#docs/other/the-record.md",
        ),
        (
            b"docs/workspace/the-record",
            b"file#docs/workspace/the-record",
        ),
        (
            b"docs/workspace/the-record.md#",
            b"file#docs/workspace/the-record.md#",
        ),
        (
            b"docs/workspace/the-record.md:zz",
            b"file#docs/workspace/the-record.md:zz",
        ),
        (
            b"docs/workspace/the-record.txt",
            b"file#docs/workspace/the-record.txt",
        ),
        (b"docs/workspace/x y.md", b"file#docs/workspace/x y.md"),
    ] {
        let job = check(RECORD, E3, &[value]);
        let data = not_ours(&[value]);
        let r = refused(decide_ref_check(&job, &data));
        assert_kind(
            r,
            Function::RefCheck,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RefSuggested {
                label: RECORD.to_vec(),
                value: value.to_vec(),
                full: full.to_vec(),
            },
        );
    }
}

// RC-72 [the-record-r18]
// RC-73 [the-record-r18]
// RC-74 [the-record-r18]
#[test]
fn the_malformed_docs_forms_are_refused_by_the_full_address_shape_check() {
    for value in [
        &b"docs/workspace/the-record.md#%20"[..],
        b"docs/workspace/the-record.md#a b",
        b"docs/workspace/the-record.md#head/x",
    ] {
        let job = check(RECORD, E3, &[value]);
        let data = answered(value, RefAnswer::Rejected);
        let r = refused(decide_ref_check(&job, &data));
        assert_kind(
            r,
            Function::RefCheck,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RefCheckShape {
                label: RECORD.to_vec(),
                value: value.to_vec(),
            },
        );
    }
}

// RC-75 [the-record-r-xbt3g]
// RC-79 [the-record-r9, the-record-r-xbt3g]
#[test]
fn lane_create_and_replace_refuse_a_malformed_ref_by_the_shape_check() {
    let r = ref_checked_against(b"lane create", b"sem-unit", b"bare word");
    assert_kind(
        r,
        Function::RefCheck,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefCheckShape {
            label: b"lane create".to_vec(),
            value: b"bare word".to_vec(),
        },
    );
}

// RC-76 [the-record-r-xbt3g]
// RC-80 [the-record-r9, the-record-r-xbt3g]
#[test]
fn lane_create_and_replace_refuse_a_retired_ref_by_its_full_address_suggestion() {
    let value = b"lanes/x-lane/report";
    let r = ref_checked_against(b"lane create", b"sem-unit", value);
    assert_kind(
        r,
        Function::RefCheck,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefSuggested {
            label: b"lane create".to_vec(),
            value: value.to_vec(),
            full: b"unit#sem-unit/lane/x-lane/report".to_vec(),
        },
    );
}

// RC-77 [the-record-r-xbt3g]
// RC-78 [the-record-r-xbt3g]
// RC-81 [the-record-r9, the-record-r-xbt3g]
// RC-82 [the-record-r9, the-record-r-xbt3g]
#[test]
fn lane_create_and_replace_refuse_an_empty_ref_by_the_shape_check() {
    let r = ref_checked_against(b"lane create", b"sem-unit", b"");
    assert_kind(
        r,
        Function::RefCheck,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefCheckShape {
            label: b"lane create".to_vec(),
            value: b"".to_vec(),
        },
    );
}

fn ref_checked_against(label: &[u8], unit: &[u8], value: &[u8]) -> Refusal {
    let job = check(label, unit, &[value]);
    let token = suggestion_value(value);
    refused(decide_ref_check(&job, &answered(token, RefAnswer::NotOurs)))
}

// RC-83 [the-record-r2]
#[test]
fn a_plain_full_address_plans_with_the_owners_not_ours_and_a_docs_path_is_suggested_as_a_file() {
    let plain = b"unit#x-unit/entry/2026-09-27-x-e1";
    let job = check(RECORD, b"x-unit", &[plain]);
    let data = not_ours(&[plain]);
    match data.asks() {
        [Ask::RefFull { value, answer }] => {
            assert_eq!(value.as_slice(), plain);
            assert_eq!(answer, &RefAnswer::NotOurs);
        }
        other => panic!("expected the plain ref's one owner question, got {other:?}"),
    }
    let plan = planned(decide_ref_check(&job, &data));
    assert!(plan.writes.is_empty());
    let docs = b"docs/x/y.md";
    let job = check(RECORD, b"x-unit", &[docs]);
    let data = not_ours(&[docs]);
    let r = refused(decide_ref_check(&job, &data));
    assert_kind(
        r,
        Function::RefCheck,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefSuggested {
            label: RECORD.to_vec(),
            value: docs.to_vec(),
            full: b"file#docs/x/y.md".to_vec(),
        },
    );
}

// RC-84 [the-record-r14]
#[test]
fn a_retired_ideas_file_target_suggests_its_store_address() {
    assert_suggested(b"refs-to", b"<unit>", b"IDEAS.md#y", b"store#ideas/y");
}

// RC-85 [the-record-r14]
#[test]
fn a_retired_journal_target_suggests_the_units_entry_address() {
    assert_suggested(b"refs-to", b"<unit>", b"journal#x", b"unit#<unit>/entry/x");
}

// RC-86 [the-record-r14]
#[test]
fn a_retired_knowledge_target_suggests_the_units_finding_address() {
    assert_suggested(
        b"refs-to",
        b"<unit>",
        b"knowledge#X",
        b"unit#<unit>/finding/X",
    );
}

// RC-87 [the-record-r14]
#[test]
fn a_retired_lane_report_target_suggests_the_units_lane_section_address() {
    assert_suggested(
        b"refs-to",
        b"<unit>",
        b"lane#la/report#VERDICT",
        b"unit#<unit>/lane/la/report/VERDICT",
    );
}

// RC-88 [the-record-r14]
#[test]
fn an_owner_whose_shape_breaks_after_a_lowercase_first_letter_is_malformed() {
    for value in [&b"fooBAR#x"[..], b"aB#x", b"a@b#x", b"a:b#x"] {
        let job = check(b"refs-to", b"<unit>", &[value]);
        let data = not_ours(&[value]);
        let r = refused(decide_ref_check(&job, &data));
        assert_kind(
            r,
            Function::RefCheck,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RefCheckShape {
                label: b"refs-to".to_vec(),
                value: value.to_vec(),
            },
        );
    }
}

// ---------------------------------------------------------------- the shared check for the record write plan

use ctx_core::record_write::refs::{
    added_or_changed, check_refs, check_shape, check_walk, RefStop,
};

fn ref_data(answers: &[(&[u8], AddressOutcome)]) -> Data {
    let mut d = Data::new();
    for (v, outcome) in answers {
        if let Ok(r) = Ref::new(v) {
            d.add(Ask::Address {
                address: r,
                answer: Ok(*outcome),
            });
        }
    }
    d
}

fn stop_refusal(stop: RefStop) -> Refusal {
    match stop {
        RefStop::Refused(r) => *r,
        RefStop::Lacked(l) => panic!("expected a refusal, got lack {l:?}"),
    }
}

#[test]
fn the_shared_shape_check_refuses_short_forms_and_broken_shapes() {
    let short = vec![b"finding#WHAT_IS_BUILT".to_vec()];
    let r = stop_refusal(check_shape(Function::RecordWrite, &short).expect_err("short"));
    assert_kind(
        r,
        Function::RecordWrite,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefShortForm {
            reference: b"finding#WHAT_IS_BUILT".to_vec(),
        },
    );
    for short_form in [
        &b"journal#x"[..],
        b"knowledge#x",
        b"backlog#x",
        b"lane#x",
        b"task#x",
        b"entry#x",
        b"journal.md#x",
    ] {
        let refs = vec![short_form.to_vec()];
        let r = stop_refusal(check_shape(Function::RecordWrite, &refs).expect_err("short"));
        assert!(matches!(r.kind, RefusalKind::RefShortForm { .. }));
    }
    let broken = vec![b"unit#bad ref".to_vec()];
    let r = stop_refusal(check_shape(Function::RecordWrite, &broken).expect_err("broken"));
    assert_kind(
        r,
        Function::RecordWrite,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RefBrokenShape {
            reference: b"unit#bad ref".to_vec(),
        },
    );
    let ok = vec![b"unit#one-wave-records-and-commands/finding/WHAT_IS_BUILT".to_vec()];
    assert!(check_shape(Function::RecordWrite, &ok).is_ok());
}

#[test]
fn the_shared_walk_refuses_a_missing_target_owner_not_installed_and_no_get_verb() {
    let value = b"unit#a/note/n1".to_vec();
    let refs = vec![value.clone()];
    let missing = ref_data(&[(&value, AddressOutcome::Missing)]);
    let r = stop_refusal(check_walk(&missing, Function::RecordWrite, &refs).expect_err("missing"));
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_kind(
        r,
        Function::RecordWrite,
        ERR_ENTITY_NOT_FOUND,
        RefusalKind::RefTargetMissing {
            reference: value.clone(),
        },
    );
    let nosuch = ref_data(&[(&value, AddressOutcome::NoSuchOwner)]);
    let r = stop_refusal(check_walk(&nosuch, Function::RecordWrite, &refs).expect_err("owner"));
    assert_kind(
        r,
        Function::RecordWrite,
        ERR_ENTITY_NOT_FOUND,
        RefusalKind::RefOwnerNotInstalled {
            reference: value.clone(),
            owner: b"unit".to_vec(),
        },
    );
    let noget = ref_data(&[(&value, AddressOutcome::NoGetVerb)]);
    let r = stop_refusal(check_walk(&noget, Function::RecordWrite, &refs).expect_err("no get"));
    assert_kind(
        r,
        Function::RecordWrite,
        ERR_ENTITY_NOT_FOUND,
        RefusalKind::RefOwnerNoGetVerb {
            reference: value.clone(),
            owner: b"unit".to_vec(),
        },
    );
    let seen = ref_data(&[(&value, AddressOutcome::Seen)]);
    assert!(check_walk(&seen, Function::RecordWrite, &refs).is_ok());
}

#[test]
fn the_shared_check_walks_only_added_or_changed_references() {
    let old = b"unit#ghost/note/x".to_vec();
    let new = b"unit#a/note/n1".to_vec();
    let old_s = std::slice::from_ref(&old);
    let both = vec![old.clone(), new.clone()];
    assert_eq!(added_or_changed(old_s, old_s), Vec::<Vec<u8>>::new());
    assert_eq!(added_or_changed(old_s, &both), vec![new.clone()]);
    // an old untouched dangling reference is not re-walked, with empty data
    assert!(check_refs(&Data::new(), Function::RecordWrite, old_s, old_s).is_ok());
    // a new reference not answered is a lack
    match check_refs(&Data::new(), Function::RecordWrite, old_s, &both) {
        Err(RefStop::Lacked(Lacked::Address { address })) => {
            assert_eq!(address.as_bytes(), new.as_slice());
        }
        other => panic!("expected a lack, got {other:?}"),
    }
    // a new reference walked and seen passes even when the old one is dangling
    let data = ref_data(&[(&new, AddressOutcome::Seen)]);
    assert!(check_refs(&data, Function::RecordWrite, old_s, &both).is_ok());
    // a new reference walked and missing refuses
    let missing = ref_data(&[(&new, AddressOutcome::Missing)]);
    let r = stop_refusal(
        check_refs(&missing, Function::RecordWrite, old_s, &both).expect_err("missing"),
    );
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
}
