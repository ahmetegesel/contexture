//! The record crate's refusal renderer held from its public surface for the store and
//! configuration family: every store grammar sentence arm through the refusal line and body,
//! every conformance violation line, and the broken reference shape sentence with its escapes.
//! No product source changes: these tests call `ctx_record::refusal` from outside the crate.

#![cfg(test)]

use ctx_core::contract::{
    Code, Function, Refusal, RefusalKind, ERR_CONFLICT, ERR_ENTITY_EXISTS, ERR_ENTITY_NOT_FOUND,
    ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION,
};
use ctx_core::store_text::{StoreTextKind as K, StoreViolation as V, ERR_SCHEMA_VIOLATION};
use ctx_record::refusal::{self, Form};

fn text(b: Vec<u8>) -> String {
    String::from_utf8(b).expect("utf8 renderer bytes")
}

fn f(s: &str) -> Vec<u8> {
    s.as_bytes().to_vec()
}

// SC-26 [store-r7]
// SC-41 [store-r1, store-r4]
// SC-42 [store-r1, store-r4]
// SC-43 [store-r1, store-r4]
// SC-44 [store-r1, store-r4]
// SC-45 [store-r1, store-r4]
// SC-46 [store-r1, store-r4]
// SC-47 [store-r1, store-r4]
// SC-50 [store-r1, store-r4]
// SC-78 [store-r2, store-r4]
// SC-105 [store-r4]
// SC-106 [store-r4]
// SC-112 [store-r4]
// SC-113 [store-r4]
// SC-114 [store-r4]
// SC-120 [store-r4]
// SC-121 [store-r4]
// SC-123 [store-r4]
// SC-124 [store-r4]
// SC-127 [store-r4]
// SC-129 [store-r4]
// SC-130 [store-r4]
// SC-131 [store-r4]
// SC-133 [store-r4]
#[test]
fn store_grammar_arms_read_todays_sentences_through_body_and_line() {
    let grammar = "a field line is <name>: <required|optional> <line|block> [list] [one-of <A|B|...>] [default <value>]";
    let reserved =
        "the name is reserved (any name starting with add-, any name starting with remove-)";
    let cases: Vec<(K, usize, String)> = vec![
        (K::DeclarationCarriageReturn, 3, "declaration line 3 holds a carriage return".into()),
        (K::DeclarationNotUtf8, 3, "declaration line 3 is not valid UTF-8".into()),
        (K::DeclarationEmpty, 2, "declaration line 2 is empty".into()),
        (K::DeclarationGrammar, 5, format!("declaration line 5: {grammar}")),
        (K::FieldNameShape { field: f("a") }, 0, "field 'a': a field name is lowercase letters, digits, underscore, and dash, starting with a letter".into()),
        (K::FieldReserved { field: f("a") }, 0, format!("field 'a': {reserved}")),
        (K::FieldTwice { field: f("a") }, 0, "field 'a': declared twice".into()),
        (K::FieldTrailingBlank { field: f("a") }, 0, "field 'a': the line ends with a blank".into()),
        (K::FieldDoubledBlank { field: f("a") }, 0, "field 'a': the line holds a doubled blank".into()),
        (K::FieldGrammar { field: f("a") }, 0, format!("field 'a': {grammar}")),
        (K::FieldPresence { field: f("a"), word: f("need") }, 0, "field 'a': the presence clause is required or optional, not 'need'".into()),
        (K::FieldShape { field: f("a"), word: f("wide") }, 0, "field 'a': the shape clause is line or block, not 'wide'".into()),
        (K::FieldOneOfEmpty { field: f("a") }, 0, "field 'a': the one-of clause names no value".into()),
        (K::FieldOneOfValueEmpty { field: f("a"), set: f("A||B") }, 0, "field 'a': the one-of set 'A||B' holds an empty value".into()),
        (K::FieldClauseAfterOneOf { field: f("a"), word: f("list") }, 0, "field 'a': a clause after one-of ('list'): only a default may follow the one-of set".into()),
        (K::FieldDefaultEmpty { field: f("a") }, 0, "field 'a': the default clause takes a value".into()),
        (K::FieldUnknownClause { field: f("a"), rest: f("wide") }, 0, format!("field 'a': unknown clause 'wide' ({grammar})")),
        (K::FieldBlockList { field: f("a") }, 0, "field 'a': a block field cannot be a list (no write form adds a block item)".into()),
        (K::FieldBlockOneOf { field: f("a") }, 0, "field 'a': a block field takes no one-of set".into()),
        (K::FieldBlockDefault { field: f("a") }, 0, "field 'a': a block field takes no default".into()),
        (K::FieldListDefault { field: f("a") }, 0, "field 'a': a list field takes no default".into()),
        (K::FieldRequiredDefault { field: f("a") }, 0, "field 'a': a required field takes no default (a default fills an absent optional field)".into()),
        (K::FieldTodayOneOf { field: f("a") }, 0, "field 'a': a today default cannot satisfy a one-of set".into()),
        (K::FieldDefaultNotInSet { field: f("a"), default: f("Z"), set: f("X|Y") }, 0, "field 'a': the default 'Z' is not one of X|Y".into()),
        (K::ActionMalformed { line: 2 }, 0, "action line 2 is malformed".into()),
        (K::FieldValueNotUtf8 { field: f("a") }, 0, "field 'a': the value is not valid UTF-8".into()),
        (K::FieldLineNewline { field: f("a") }, 0, "field 'a': a line value holds a newline or a carriage return".into()),
        (K::FieldBlockNul { field: f("a") }, 0, "field 'a': the block body holds a NUL byte".into()),
        (K::FieldBlockCarriage { field: f("a") }, 0, "field 'a': the block body holds a carriage return".into()),
        (K::FieldEmptyValue { field: f("a") }, 0, "field 'a': an empty value (unset removes a field)".into()),
        (K::FieldNotDeclared { field: f("a") }, 0, "field 'a' is not declared".into()),
        (K::FieldValueNotInSet { field: f("a"), value: f("Z"), set: f("X|Y") }, 0, "field 'a': 'Z' is not one of X|Y".into()),
        (K::FieldLineExpectedBlock { field: f("a") }, 0, "field 'a' is a line field, not a block".into()),
        (K::FieldBlockExpectedLine { field: f("a") }, 0, "field 'a' is a block field: its value comes as a block".into()),
        (K::FieldListSetRefused { field: f("a") }, 0, "field 'a' is a list: add or remove its items".into()),
        (K::FieldSingleAddRefused { field: f("a") }, 0, "field 'a' is single: set its value".into()),
        (K::FieldAlreadyHolds { field: f("a"), value: f("v") }, 0, "field 'a' already holds 'v'".into()),
        (K::FieldHoldsNoItem { field: f("a"), value: f("v") }, 0, "field 'a' holds no item 'v'".into()),
        (K::FieldRequiredUnset { field: f("a") }, 0, "field 'a' is required: unset would leave it absent".into()),
        (K::FieldRequiredRemove { field: f("a") }, 0, "field 'a' is required: remove would leave it absent".into()),
        (K::FieldRequiredAbsent { field: f("a") }, 0, "field 'a' is required and absent".into()),
        (K::RecordMalformed { line: 4 }, 0, "the record is malformed at line 4".into()),
        (K::RecordFieldTwice { line: 4, field: f("a") }, 0, "the record is malformed at line 4: field 'a' appears twice".into()),
    ];
    for (kind, line, want) in cases {
        let sentence = text(refusal::store_text_body(&kind, line));
        assert_eq!(sentence, want, "store_text_body for {kind:?}");
        let r = Refusal::new(
            Function::StorePut,
            ERR_INVALID_ARGUMENT,
            RefusalKind::StoreGrammar {
                kind: kind.clone(),
                line,
            },
        );
        assert_eq!(text(refusal::body(&r)), want, "body for {kind:?}");
        assert_eq!(
            text(refusal::line(&r, Form::Line)),
            format!("store put: error: {want} (ERR_INVALID_ARGUMENT)\n"),
            "line for {kind:?}"
        );
        assert_eq!(
            text(refusal::line(&r, Form::Door)),
            format!("store.put: error: {want} (ERR_INVALID_ARGUMENT)\n"),
            "door line for {kind:?}"
        );
    }
}

// SC-27 [store-r7, store-r6]
// SC-29 [store-r7, store-r6]
// SC-40 [store-r6]
#[test]
fn store_violation_lines_read_todays_sentences() {
    let cases: Vec<(V, &str)> = vec![
        (
            V::RequiredAbsent { field: f("what") },
            "what: required and absent\n",
        ),
        (
            V::LineForBlock { field: f("what") },
            "what: stored as a line where a block is declared\n",
        ),
        (
            V::BlockForLine { field: f("what") },
            "what: stored as a block where a line is declared\n",
        ),
        (
            V::Count {
                field: f("what"),
                count: 2,
            },
            "what: holds 2 values where one is declared\n",
        ),
        (
            V::NotInSet {
                field: f("status"),
                value: f("MAYBE"),
                set: f("OPEN|DONE"),
            },
            "status: 'MAYBE' is not one of OPEN|DONE\n",
        ),
        (
            V::Leftover { field: f("colour") },
            "colour: not declared (a leftover field)\n",
        ),
    ];
    for (v, want) in cases {
        assert_eq!(text(refusal::store_violation_line(&v)), want, "{v:?}");
    }
}

// SC-21 [the-record-r18, modules-r-data1]
// SC-84 [the-record-r18]
// SC-85 [the-record-r18]
// SC-86 [the-record-r18]
// SC-87 [the-record-r18]
// SC-88 [the-record-r18]
// SC-89 [the-record-r18]
// SC-90 [the-record-r18]
// SC-91 [the-record-r18]
// SC-92 [the-record-r18]
// SC-117 [store-r4, the-record-r18]
// SC-118 [store-r4, the-record-r18]
#[test]
fn the_broken_reference_shape_sentence_reads_todays_bytes_with_its_escapes() {
    let cases: [(&[u8], &str); 11] = [
        (b"#slug", "#slug"),
        (b"Owner#x", "Owner#x"),
        (b"a b#c", "a b#c"),
        (b"bareword", "bareword"),
        (b"free text reference", "free text reference"),
        (b"store#\"quoted\"", "store#\"quoted\""),
        (b"unit#", "unit#"),
        (b"unit#x y", "unit#x y"),
        (b"unit#x\\fy", "unit#x\\\\fy"),
        (b"unit#u/task/a\tb", "unit#u/task/a\\tb"),
        ("unit#u/task/a\u{a0}b".as_bytes(), "unit#u/task/a\u{a0}b"),
    ];
    for (reference, escaped) in cases {
        let want_body = format!(
            "malformed ref '{escaped}': a reference is <owner>#<path>, one token without blanks, control characters, or double quotes"
        );
        let r = Refusal::new(
            Function::StorePut,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RefBrokenShape {
                reference: reference.to_vec(),
            },
        );
        assert_eq!(text(refusal::body(&r)), want_body, "{escaped}");
        assert_eq!(
            text(refusal::line(&r, Form::Line)),
            format!("store put: error: {want_body} (ERR_INVALID_ARGUMENT)\n")
        );
        assert_eq!(
            text(refusal::line(&r, Form::Door)),
            format!("store.put: error: {want_body} (ERR_INVALID_ARGUMENT)\n")
        );
    }
}

#[test]
fn declaration_grammar_and_rule_refusals_render_their_sentences() {
    let cases: Vec<(K, Code, String, bool)> = vec![
        (
            K::DeclarationRemove { value: f("sometimes") },
            ERR_INVALID_ARGUMENT,
            "remove takes never, not 'sometimes'".into(),
            false,
        ),
        (
            K::MoveGrammar { line: 2 },
            ERR_INVALID_ARGUMENT,
            "declaration move line 2 is malformed (act from <statuses|none> to <statuses> [needs a, b])".into(),
            false,
        ),
        (
            K::DeclarationMissing { field: f("name") },
            ERR_SCHEMA_VIOLATION,
            "declaration lacks field 'name'".into(),
            false,
        ),
        (
            K::DeclarationUnknown { field: f("colour") },
            ERR_SCHEMA_VIOLATION,
            "declaration holds unknown field 'colour'".into(),
            false,
        ),
        (
            K::DeclarationMinting { value: f("drawn") },
            ERR_SCHEMA_VIOLATION,
            "minting takes given or generated, not 'drawn'".into(),
            false,
        ),
        (
            K::DeclarationModuleShape { module: f("-ideas") },
            ERR_SCHEMA_VIOLATION,
            "malformed module '-ideas' (lowercase letters, digits, dot, underscore, and dash, starting with a letter or digit)".into(),
            false,
        ),
        (
            K::DeclarationShape { field: f("module") },
            ERR_SCHEMA_VIOLATION,
            "declaration field 'module' takes one line".into(),
            false,
        ),
        (
            K::DeclarationPathShape { value: f("_bad") },
            ERR_SCHEMA_VIOLATION,
            "malformed declaration path '_bad' (lowercase letters, digits, dot, underscore, and dash per segment, starting with a letter or digit)".into(),
            false,
        ),
        (
            K::DeclarationMechanicalMissing { field: f("_born") },
            ERR_SCHEMA_VIOLATION,
            "declaration lacks mechanical field '_born'".into(),
            false,
        ),
        (
            K::DeclarationMechanicalValue { field: f("_version"), value: f("zero") },
            ERR_SCHEMA_VIOLATION,
            "declaration mechanical field '_version' reads 'zero'".into(),
            false,
        ),
        (
            K::DeclarationDuplicate { module: f("ideas"), parent: f(""), name: f("idea") },
            ERR_ENTITY_EXISTS,
            "container 'idea' of module 'ideas' is declared twice under parent ''".into(),
            false,
        ),
        (
            K::NeverFieldChanged { field: f("dumped"), container: f("idea") },
            ERR_SCHEMA_VIOLATION,
            "field 'dumped' never changes in container 'idea'".into(),
            true,
        ),
        (
            K::MoveRefused { from: f("PICKED"), to: f("DROPPED"), container: f("idea") },
            ERR_INVALID_TRANSITION,
            "status 'PICKED' changes to 'DROPPED' only along a listed move; container 'idea' lists none".into(),
            true,
        ),
        (
            K::MoveNeedsField { move_name: f("drop"), field: f("reason") },
            ERR_INVALID_TRANSITION,
            "move 'drop' needs 'reason'".into(),
            true,
        ),
        (
            K::KindNeverRemoved { container: f("unit/note") },
            ERR_INVALID_TRANSITION,
            "container 'unit/note' is never removed".into(),
            true,
        ),
        (
            K::ContainerNotDeclared { container: f("unit/scope") },
            ERR_SCHEMA_VIOLATION,
            "container 'unit/scope' is not declared".into(),
            true,
        ),
        (
            K::FieldNotDeclaredInContainer { field: f("colour"), container: f("unit/scope") },
            ERR_SCHEMA_VIOLATION,
            "field 'colour' is not declared in container 'unit/scope'".into(),
            true,
        ),
    ];
    for (kind, code, want, record_write) in cases {
        let sentence = text(refusal::store_text_body(&kind, 0));
        assert_eq!(sentence, want, "store_text_body for {kind:?}");
        let r = Refusal::new(
            Function::StorePut,
            code,
            RefusalKind::StoreGrammar {
                kind: kind.clone(),
                line: 0,
            },
        );
        assert_eq!(text(refusal::body(&r)), want, "body for {kind:?}");
        let label = if record_write {
            "record.write"
        } else {
            "store put"
        };
        let door_label = if record_write {
            "record.write"
        } else {
            "store.put"
        };
        let code_str = String::from_utf8(code.as_bytes().to_vec()).expect("code utf8");
        assert_eq!(
            text(refusal::line(&r, Form::Line)),
            format!("{label}: error: {want} ({code_str})\n"),
            "line for {kind:?}"
        );
        assert_eq!(
            text(refusal::line(&r, Form::Door)),
            format!("{door_label}: error: {want} ({code_str})\n"),
            "door line for {kind:?}"
        );
    }
}

#[test]
fn record_write_refusal_kinds_render_the_pinned_door_lines() {
    let cases: Vec<(RefusalKind, Code, &str)> = vec![
        (
            RefusalKind::RecordMechanicalField {
                field: f("_version"),
            },
            ERR_INVALID_ARGUMENT,
            "field '_version' is filled by the shared logic",
        ),
        (
            RefusalKind::RecordMalformedCondition { value: f("two") },
            ERR_INVALID_ARGUMENT,
            "malformed if-version 'two' (name a version or absent)",
        ),
        (
            RefusalKind::RecordVersionConflict {
                record: f("alpha/scope/begin-the-work"),
                expected: 1,
                found: 2,
            },
            ERR_CONFLICT,
            "'alpha/scope/begin-the-work' stands at version 2, not 1",
        ),
        (
            RefusalKind::RecordNotFound {
                record: f("alpha/scope/begin-the-work"),
            },
            ERR_ENTITY_NOT_FOUND,
            "record 'alpha/scope/begin-the-work' not found",
        ),
        (
            RefusalKind::RecordAlreadyExists {
                record: f("alpha/scope/ship-the-door"),
                version: 2,
            },
            ERR_ENTITY_EXISTS,
            "record 'alpha/scope/ship-the-door' already exists at version 2",
        ),
        (
            RefusalKind::RecordRemovedNameReused {
                record: f("memo/m1"),
                why: f("the memo was let go"),
            },
            ERR_ENTITY_EXISTS,
            "'memo/m1' was removed: the memo was let go; a removed name is never reused",
        ),
        (
            RefusalKind::RecordRemovalNoReason,
            ERR_INVALID_ARGUMENT,
            "a removal carries its reason",
        ),
        (
            RefusalKind::RecordStretchMissing {
                part: f("objective"),
            },
            ERR_INVALID_ARGUMENT,
            "the text to replace is not in objective",
        ),
        (
            RefusalKind::RecordStretchRepeated {
                part: f("objective"),
            },
            ERR_INVALID_ARGUMENT,
            "the text to replace stands more than once in objective",
        ),
    ];
    for (kind, code, want) in cases {
        let r = Refusal::new(Function::RecordWrite, code, kind.clone());
        assert_eq!(text(refusal::body(&r)), want, "body for {kind:?}");
        let code_str = String::from_utf8(code.as_bytes().to_vec()).expect("code utf8");
        assert_eq!(
            text(refusal::line(&r, Form::Door)),
            format!("record.write: error: {want} ({code_str})\n"),
            "door line for {kind:?}"
        );
        assert_eq!(
            text(refusal::line(&r, Form::Line)),
            format!("record.write: error: {want} ({code_str})\n"),
            "line for {kind:?}"
        );
    }
}
