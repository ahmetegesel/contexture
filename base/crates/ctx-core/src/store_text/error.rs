//! The store grammar's failures as kinds: the field declaration check, the record read, the
//! write forms, and the conformance lines each name the values they carry; the one renderer in
//! the record crate makes today's sentence. The core composes no sentence here.

use crate::contract::{Bytes, Code};

/// A store grammar failure's kind, with the values the sentence names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreTextKind {
    // the field declaration check
    DeclarationCarriageReturn,
    DeclarationNotUtf8,
    DeclarationEmpty,
    DeclarationGrammar,
    FieldNameShape {
        field: Bytes,
    },
    FieldReserved {
        field: Bytes,
    },
    FieldTwice {
        field: Bytes,
    },
    FieldTrailingBlank {
        field: Bytes,
    },
    FieldDoubledBlank {
        field: Bytes,
    },
    FieldGrammar {
        field: Bytes,
    },
    FieldPresence {
        field: Bytes,
        word: Bytes,
    },
    FieldShape {
        field: Bytes,
        word: Bytes,
    },
    FieldOneOfEmpty {
        field: Bytes,
    },
    FieldOneOfValueEmpty {
        field: Bytes,
        set: Bytes,
    },
    FieldClauseAfterOneOf {
        field: Bytes,
        word: Bytes,
    },
    FieldDefaultEmpty {
        field: Bytes,
    },
    FieldUnknownClause {
        field: Bytes,
        rest: Bytes,
    },
    FieldBlockList {
        field: Bytes,
    },
    FieldBlockOneOf {
        field: Bytes,
    },
    FieldBlockDefault {
        field: Bytes,
    },
    FieldListDefault {
        field: Bytes,
    },
    FieldRequiredDefault {
        field: Bytes,
    },
    FieldTodayOneOf {
        field: Bytes,
    },
    FieldDefaultNotInSet {
        field: Bytes,
        default: Bytes,
        set: Bytes,
    },
    DeclarationRemove {
        value: Bytes,
    },
    MoveGrammar {
        line: usize,
    },
    // the declaration record
    DeclarationMissing {
        field: Bytes,
    },
    DeclarationUnknown {
        field: Bytes,
    },
    DeclarationMinting {
        value: Bytes,
    },
    DeclarationModuleShape {
        module: Bytes,
    },
    DeclarationShape {
        field: Bytes,
    },
    DeclarationPathShape {
        value: Bytes,
    },
    DeclarationMechanicalMissing {
        field: Bytes,
    },
    DeclarationMechanicalValue {
        field: Bytes,
        value: Bytes,
    },
    DeclarationDuplicate {
        module: Bytes,
        parent: Bytes,
        name: Bytes,
    },
    // the three declaration rules
    NeverFieldChanged {
        field: Bytes,
        container: Bytes,
    },
    MoveRefused {
        from: Bytes,
        to: Bytes,
        container: Bytes,
    },
    MoveNeedsField {
        move_name: Bytes,
        field: Bytes,
    },
    KindNeverRemoved {
        container: Bytes,
    },
    ContainerNotDeclared {
        container: Bytes,
    },
    FieldNotDeclaredInContainer {
        field: Bytes,
        container: Bytes,
    },
    // the write forms
    ActionMalformed {
        line: usize,
    },
    FieldValueNotUtf8 {
        field: Bytes,
    },
    FieldLineNewline {
        field: Bytes,
    },
    FieldBlockNul {
        field: Bytes,
    },
    FieldBlockCarriage {
        field: Bytes,
    },
    FieldEmptyValue {
        field: Bytes,
    },
    FieldNotDeclared {
        field: Bytes,
    },
    FieldValueNotInSet {
        field: Bytes,
        value: Bytes,
        set: Bytes,
    },
    FieldLineExpectedBlock {
        field: Bytes,
    },
    FieldBlockExpectedLine {
        field: Bytes,
    },
    FieldListSetRefused {
        field: Bytes,
    },
    FieldSingleAddRefused {
        field: Bytes,
    },
    FieldAlreadyHolds {
        field: Bytes,
        value: Bytes,
    },
    FieldHoldsNoItem {
        field: Bytes,
        value: Bytes,
    },
    FieldRequiredUnset {
        field: Bytes,
    },
    FieldRequiredRemove {
        field: Bytes,
    },
    FieldRequiredAbsent {
        field: Bytes,
    },
    // the record read
    RecordMalformed {
        line: usize,
    },
    RecordFieldTwice {
        line: usize,
        field: Bytes,
    },
}

/// A store grammar failure: its code, its kind, and the line a declaration check or a record read
/// names (0 when the sentence takes no line). The data file reader rewords the line for its own
/// program; the store verbs' renderer makes the command line's sentence from the kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreTextError {
    pub code: Code,
    pub kind: StoreTextKind,
    pub line: usize,
}

impl StoreTextError {
    pub fn new(code: Code, kind: StoreTextKind) -> StoreTextError {
        StoreTextError {
            code,
            kind,
            line: 0,
        }
    }

    pub fn at_line(mut self, line: usize) -> StoreTextError {
        self.line = line;
        self
    }
}

/// One line of a container's conformance answer: the field and what breaks the declaration. The
/// renderer makes the line, the newline included.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreViolation {
    RequiredAbsent {
        field: Bytes,
    },
    LineForBlock {
        field: Bytes,
    },
    BlockForLine {
        field: Bytes,
    },
    Count {
        field: Bytes,
        count: usize,
    },
    NotInSet {
        field: Bytes,
        value: Bytes,
        set: Bytes,
    },
    Leftover {
        field: Bytes,
    },
}
