//! The field declaration check: every line of a container's field declaration, as the
//! module library's fields_decl_check answers it. The rules live here; a refused line is a kind
//! the renderer turns into today's sentence.

use super::error::{StoreTextError, StoreTextKind, StoreViolation};
use super::record::{self as records, Field, Record, Shape};
use crate::contract::{Code, ERR_INVALID_ARGUMENT};

/// The field validator's code for a write that breaks a container's declaration, the store
/// grammar's own, outside the core code table.
pub const ERR_SCHEMA_VIOLATION: Code = Code::new(b"ERR_SCHEMA_VIOLATION");

pub const RESERVED: [&str; 9] = [
    "json",
    "limit",
    "type",
    "mode",
    "container",
    "id",
    "ref",
    "unset",
    "stdin",
];
pub const RESERVED_PREFIXES: [&str; 2] = ["add-", "remove-"];

pub fn reserved(name: &[u8]) -> bool {
    RESERVED.iter().any(|r| name == r.as_bytes())
        || RESERVED_PREFIXES
            .iter()
            .any(|p| name.starts_with(p.as_bytes()))
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// awk's substr(s, m[, n]) over bytes, 1 based and clamped.
fn substr(s: &[u8], m: i64, n: Option<i64>) -> &[u8] {
    let len = s.len() as i64;
    let start = m.max(1);
    let end = match n {
        Some(n) => (m + n - 1).min(len),
        None => len,
    };
    if end < start {
        return &[];
    }
    &s[(start - 1) as usize..end as usize]
}

/// awk's index(s, t), 1 based, 0 for none.
fn index(s: &[u8], t: &[u8]) -> usize {
    find(s, t).map_or(0, |i| i + 1)
}

fn word(s: &[u8]) -> &[u8] {
    match s.iter().position(|&c| c == b' ') {
        Some(i) => &s[..i],
        None => s,
    }
}

fn ltrim(s: &[u8]) -> &[u8] {
    let i = s.iter().position(|&c| c != b' ').unwrap_or(s.len());
    &s[i..]
}

fn name_ok(n: &[u8]) -> bool {
    match n.first() {
        Some(c) if c.is_ascii_lowercase() => n
            .iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-'),
        _ => false,
    }
}

/// Every field line checked in order: `Ok(())`, or the first malformed line's kind.
///
/// # Errors
///
/// Returns the first refused line as the shared grammar's carrier: its line set, its code
/// `ERR_INVALID_ARGUMENT`, and the kind the renderer turns into the declaration grammar's words.
pub fn decl_check(lines: &[&[u8]]) -> Result<(), StoreTextError> {
    let mut declared: Vec<&[u8]> = Vec::new();
    for (i0, &l) in lines.iter().enumerate() {
        let i = i0 + 1;
        let fail =
            |kind: StoreTextKind| Err(StoreTextError::new(ERR_INVALID_ARGUMENT, kind).at_line(i));
        if l.contains(&b'\r') {
            return fail(StoreTextKind::DeclarationCarriageReturn);
        }
        if std::str::from_utf8(l).is_err() {
            return fail(StoreTextKind::DeclarationNotUtf8);
        }
        if l.is_empty() {
            return fail(StoreTextKind::DeclarationEmpty);
        }
        let c = index(l, b":");
        if c < 2 {
            return fail(StoreTextKind::DeclarationGrammar);
        }
        let name = &l[..c - 1];
        let field = |kind: StoreTextKind| fail(kind);
        if !name_ok(name) {
            return field(StoreTextKind::FieldNameShape {
                field: name.to_vec(),
            });
        }
        if reserved(name) {
            return field(StoreTextKind::FieldReserved {
                field: name.to_vec(),
            });
        }
        if declared.contains(&name) {
            return field(StoreTextKind::FieldTwice {
                field: name.to_vec(),
            });
        }
        if l.last() == Some(&b' ') {
            return field(StoreTextKind::FieldTrailingBlank {
                field: name.to_vec(),
            });
        }
        if index(l, b"  ") > 0 {
            return field(StoreTextKind::FieldDoubledBlank {
                field: name.to_vec(),
            });
        }
        let mut rest: &[u8] = &l[c..];
        if rest.first() != Some(&b' ') {
            return field(StoreTextKind::FieldGrammar {
                field: name.to_vec(),
            });
        }
        rest = ltrim(rest);
        let w = word(rest);
        rest = ltrim(&rest[w.len()..]);
        if w != b"required" && w != b"optional" {
            return field(StoreTextKind::FieldPresence {
                field: name.to_vec(),
                word: w.to_vec(),
            });
        }
        let required = w == b"required";
        let w = word(rest);
        rest = ltrim(&rest[w.len()..]);
        if w != b"line" && w != b"block" {
            return field(StoreTextKind::FieldShape {
                field: name.to_vec(),
                word: w.to_vec(),
            });
        }
        let block = w == b"block";
        let mut list = false;
        if word(rest) == b"list" {
            list = true;
            rest = ltrim(substr(rest, 5, None));
        }
        let mut set: Vec<u8> = Vec::new();
        let mut oneof: Vec<Vec<u8>> = Vec::new();
        let mut hasset = false;
        let owned_rest: Vec<u8>;
        if word(rest) == b"one-of" {
            let mut s = substr(rest, 7, None).to_vec();
            s.push(b' ');
            let p = index(&s, b" default ") as i64;
            if p > 0 {
                set = substr(&s, 2, Some(p - 2)).to_vec();
                let r = substr(&s, p + 1, None);
                owned_rest = substr(r, 1, Some(r.len() as i64 - 1)).to_vec();
            } else {
                set = substr(&s, 2, Some(s.len() as i64 - 2)).to_vec();
                owned_rest = Vec::new();
            }
            if set.is_empty() {
                return field(StoreTextKind::FieldOneOfEmpty {
                    field: name.to_vec(),
                });
            }
            for v in set.split(|&c| c == b'|') {
                if v.is_empty() {
                    return field(StoreTextKind::FieldOneOfValueEmpty {
                        field: name.to_vec(),
                        set: set.clone(),
                    });
                }
                for w in v.split(|&c| c == b' ').skip(1) {
                    if w == b"list" || w == b"one-of" {
                        return field(StoreTextKind::FieldClauseAfterOneOf {
                            field: name.to_vec(),
                            word: w.to_vec(),
                        });
                    }
                }
                oneof.push(v.to_vec());
            }
            hasset = true;
        } else {
            owned_rest = rest.to_vec();
        }
        let rest = owned_rest;
        let mut def: Vec<u8> = Vec::new();
        let mut hasdef = false;
        let mut leftover = rest.as_slice();
        if word(&rest) == b"default" {
            def = substr(&rest, 9, None).to_vec();
            if def.is_empty() {
                return field(StoreTextKind::FieldDefaultEmpty {
                    field: name.to_vec(),
                });
            }
            hasdef = true;
            leftover = &[];
        }
        if !leftover.is_empty() {
            return field(StoreTextKind::FieldUnknownClause {
                field: name.to_vec(),
                rest: leftover.to_vec(),
            });
        }
        if block && list {
            return field(StoreTextKind::FieldBlockList {
                field: name.to_vec(),
            });
        }
        if block && hasset {
            return field(StoreTextKind::FieldBlockOneOf {
                field: name.to_vec(),
            });
        }
        if block && hasdef {
            return field(StoreTextKind::FieldBlockDefault {
                field: name.to_vec(),
            });
        }
        if list && hasdef {
            return field(StoreTextKind::FieldListDefault {
                field: name.to_vec(),
            });
        }
        if hasdef && required {
            return field(StoreTextKind::FieldRequiredDefault {
                field: name.to_vec(),
            });
        }
        if hasdef && hasset && def == b"today" {
            return field(StoreTextKind::FieldTodayOneOf {
                field: name.to_vec(),
            });
        }
        if hasdef && hasset && !oneof.contains(&def) {
            return field(StoreTextKind::FieldDefaultNotInSet {
                field: name.to_vec(),
                default: def,
                set,
            });
        }
        declared.push(name);
    }
    Ok(())
}

/// The field names the record JSON prints as lists: every field line whose fourth word is
/// `list`, then the reserved `ref`. The declaration's raw lines, so a read that never parsed the
/// declaration still answers the same names; the doorway and the store verbs share it.
pub fn list_names(field_lines: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut names = Vec::new();
    for fl in field_lines {
        let words: Vec<&[u8]> = fl.split(|&c| c == b' ').filter(|w| !w.is_empty()).collect();
        if words.get(3).is_some_and(|w| *w == b"list") {
            if let Some(colon) = fl.iter().position(|&c| c == b':') {
                names.push(fl[..colon].to_vec());
            }
        }
    }
    names.push(b"ref".to_vec());
    names
}

/// One declared field, its clauses read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldDecl {
    pub name: Vec<u8>,
    pub required: bool,
    pub block: bool,
    pub list: bool,
    /// The one-of values and the set as written (`OPEN|DONE`), when the clause is given.
    pub oneof: Option<(Vec<Vec<u8>>, Vec<u8>)>,
    pub default: Option<Vec<u8>>,
}

/// A container's field declaration in declaration order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Decl {
    pub fields: Vec<FieldDecl>,
}

impl Decl {
    /// The declaration read after its every line is checked; the checks and their messages are
    /// `decl_check`'s, so a malformed line refuses before the clauses are read.
    ///
    /// # Errors
    ///
    /// Returns the first malformed declaration line as the storage carrier, exactly as
    /// [`decl_check`] does.
    pub fn parse<S: AsRef<[u8]>>(lines: &[S]) -> Result<Decl, StoreTextError> {
        let refs: Vec<&[u8]> = lines.iter().map(|l| l.as_ref()).collect();
        decl_check(&refs)?;
        let fields = refs.iter().map(|l| read_line(l)).collect();
        Ok(Decl { fields })
    }

    pub fn field(&self, name: &[u8]) -> Option<&FieldDecl> {
        self.fields.iter().find(|f| f.name == name)
    }

    /// The declared names in declaration order, owned for the emitter.
    pub fn names(&self) -> Vec<Vec<u8>> {
        self.fields.iter().map(|f| f.name.clone()).collect()
    }
}

/// The clauses of one line, read without a refusal; a caller checks the lines first.
fn read_line(l: &[u8]) -> FieldDecl {
    let c = index(l, b":");
    let name = if c >= 2 {
        l[..c - 1].to_vec()
    } else {
        Vec::new()
    };
    let mut rest: Vec<u8> = if c >= 1 {
        ltrim(&l[c..]).to_vec()
    } else {
        Vec::new()
    };
    let w = word(&rest).to_vec();
    rest = ltrim(&rest[w.len()..]).to_vec();
    let required = w == b"required";
    let w = word(&rest).to_vec();
    rest = ltrim(&rest[w.len()..]).to_vec();
    let block = w == b"block";
    let mut list = false;
    if word(&rest) == b"list" {
        list = true;
        rest = ltrim(rest.get(4..).unwrap_or_default()).to_vec();
    }
    let mut oneof = None;
    let mut def = None;
    if word(&rest) == b"one-of" {
        let mut s = rest.get(6..).unwrap_or_default().to_vec();
        s.push(b' ');
        let p = index(&s, b" default ") as i64;
        let (set, after): (Vec<u8>, Vec<u8>);
        if p > 0 {
            set = substr(&s, 2, Some(p - 2)).to_vec();
            let r = substr(&s, p + 1, None);
            after = substr(r, 1, Some(r.len() as i64 - 1)).to_vec();
        } else {
            set = substr(&s, 2, Some(s.len() as i64 - 2)).to_vec();
            after = Vec::new();
        }
        oneof = Some((set.split(|&c| c == b'|').map(|v| v.to_vec()).collect(), set));
        rest = after;
    }
    if word(&rest) == b"default" {
        def = Some(rest.get(8..).unwrap_or_default().to_vec());
    }
    FieldDecl {
        name,
        required,
        block,
        list,
        oneof,
        default: def,
    }
}

/// A refused field operation is the shared grammar's carrier: the code and the kind the caller's
/// renderer frames, so a field refusal and a record refusal are one type.
pub type FieldFail = StoreTextError;

/// One write form, its value decoded (a block's body with one trailing newline removed).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Set(Vec<u8>, Vec<u8>),
    Add(Vec<u8>, Vec<u8>),
    Remove(Vec<u8>, Vec<u8>),
    Unset(Vec<u8>),
    Block(Vec<u8>, Vec<u8>),
}

impl Action {
    pub fn field(&self) -> &[u8] {
        match self {
            Action::Set(f, _)
            | Action::Add(f, _)
            | Action::Remove(f, _)
            | Action::Unset(f)
            | Action::Block(f, _) => f,
        }
    }
}

fn fail(kind: StoreTextKind) -> FieldFail {
    StoreTextError::new(ERR_INVALID_ARGUMENT, kind)
}

fn field_fail(code: Code, kind: StoreTextKind) -> FieldFail {
    StoreTextError::new(code, kind)
}

/// Apply a write's actions to the old record (empty means create), returning the canonical
/// record: store-fields.awk's apply, its checks in the same order.
///
/// # Errors
///
/// Returns `ERR_INVALID_ARGUMENT` for a malformed old record, action, or value, and
/// `ERR_ENTITY_EXISTS`, `ERR_INVALID_ARGUMENT` or the field rule's code for an action the
/// declaration refuses; the carrier's message is the validator's text.
pub fn apply(
    decl: &Decl,
    old: &[u8],
    actions: &[Action],
    today: &[u8],
) -> Result<Vec<u8>, FieldFail> {
    let create = old.is_empty();
    let mut work = records::parse(old)
        .map_err(|e| StoreTextError::new(ERR_INVALID_ARGUMENT, e.kind).at_line(e.line))?;

    for (i, a) in actions.iter().enumerate() {
        let f = a.field();
        if f.is_empty() {
            return Err(fail(StoreTextKind::ActionMalformed { line: i + 1 }));
        }
    }
    for a in actions {
        match a {
            Action::Unset(_) => {}
            Action::Set(_, v) | Action::Add(_, v) | Action::Remove(_, v) => {
                if !records::utf8_ok(v) {
                    return Err(fail(StoreTextKind::FieldValueNotUtf8 {
                        field: a.field().to_vec(),
                    }));
                }
                if v.contains(&b'\n') || v.contains(&b'\r') {
                    return Err(fail(StoreTextKind::FieldLineNewline {
                        field: a.field().to_vec(),
                    }));
                }
            }
            Action::Block(_, v) => {
                if v.contains(&0) {
                    return Err(fail(StoreTextKind::FieldBlockNul {
                        field: a.field().to_vec(),
                    }));
                }
                if !records::utf8_ok(v) {
                    return Err(fail(StoreTextKind::FieldValueNotUtf8 {
                        field: a.field().to_vec(),
                    }));
                }
                if v.contains(&b'\r') {
                    return Err(fail(StoreTextKind::FieldBlockCarriage {
                        field: a.field().to_vec(),
                    }));
                }
            }
        }
    }
    for a in actions {
        let v = match a {
            Action::Set(_, v) | Action::Add(_, v) | Action::Remove(_, v) | Action::Block(_, v) => v,
            Action::Unset(_) => continue,
        };
        if v.is_empty() {
            return Err(fail(StoreTextKind::FieldEmptyValue {
                field: a.field().to_vec(),
            }));
        }
    }
    for a in actions {
        let f = a.field();
        if decl.field(f).is_some() {
            continue;
        }
        if matches!(a, Action::Unset(_)) && work.field(f).is_some() {
            continue;
        }
        return Err(field_fail(
            ERR_SCHEMA_VIOLATION,
            StoreTextKind::FieldNotDeclared { field: f.to_vec() },
        ));
    }
    for a in actions {
        if let (Some(fd), Action::Set(_, v) | Action::Add(_, v)) = (decl.field(a.field()), a) {
            if let Some((set, text)) = &fd.oneof {
                if !set.iter().any(|x| x == v) {
                    return Err(field_fail(
                        ERR_SCHEMA_VIOLATION,
                        StoreTextKind::FieldValueNotInSet {
                            field: a.field().to_vec(),
                            value: v.clone(),
                            set: text.clone(),
                        },
                    ));
                }
            }
        }
    }
    for a in actions {
        let f = a.field();
        let Some(fd) = decl.field(f) else { continue };
        if matches!(a, Action::Unset(_)) {
            continue;
        }
        if matches!(a, Action::Block(_, _)) && !fd.block {
            return Err(fail(StoreTextKind::FieldLineExpectedBlock {
                field: f.to_vec(),
            }));
        }
        if !matches!(a, Action::Block(_, _)) && fd.block {
            return Err(fail(StoreTextKind::FieldBlockExpectedLine {
                field: f.to_vec(),
            }));
        }
        if matches!(a, Action::Set(_, _)) && fd.list {
            return Err(fail(StoreTextKind::FieldListSetRefused {
                field: f.to_vec(),
            }));
        }
        if matches!(a, Action::Add(_, _) | Action::Remove(_, _)) && !fd.list {
            return Err(fail(StoreTextKind::FieldSingleAddRefused {
                field: f.to_vec(),
            }));
        }
    }

    let mut emptied: Vec<Vec<u8>> = Vec::new();
    for a in actions {
        let f = a.field().to_vec();
        match a {
            Action::Set(_, v) => {
                work.remove(&f);
                work.fields.push(Field::line(&f, vec![v.clone()]));
            }
            Action::Block(_, v) => {
                work.remove(&f);
                work.fields.push(Field::block(&f, v.clone()));
            }
            Action::Add(_, v) => match work.field_mut(&f) {
                Some(fd) if fd.shape == Shape::Line => {
                    if fd.values.iter().any(|x| x == v) {
                        return Err(fail(StoreTextKind::FieldAlreadyHolds {
                            field: f,
                            value: v.clone(),
                        }));
                    }
                    fd.values.push(v.clone());
                }
                _ => work.fields.push(Field::line(&f, vec![v.clone()])),
            },
            Action::Remove(_, v) => {
                let Some(fd) = work.field_mut(&f).filter(|fd| fd.shape == Shape::Line) else {
                    return Err(fail(StoreTextKind::FieldHoldsNoItem {
                        field: f,
                        value: v.clone(),
                    }));
                };
                let Some(j) = fd.values.iter().position(|x| x == v) else {
                    return Err(fail(StoreTextKind::FieldHoldsNoItem {
                        field: f,
                        value: v.clone(),
                    }));
                };
                fd.values.remove(j);
                if fd.values.is_empty() {
                    work.remove(&f);
                    emptied.push(f);
                }
            }
            Action::Unset(_) => {
                if work.field(&f).is_some() {
                    emptied.push(f.clone());
                }
                work.remove(&f);
            }
        }
    }
    for fd in &decl.fields {
        if fd.required && emptied.contains(&fd.name) && work.field(&fd.name).is_none() {
            let unset = actions
                .iter()
                .any(|a| matches!(a, Action::Unset(f) if f == &fd.name));
            let kind = if unset {
                StoreTextKind::FieldRequiredUnset {
                    field: fd.name.clone(),
                }
            } else {
                StoreTextKind::FieldRequiredRemove {
                    field: fd.name.clone(),
                }
            };
            return Err(field_fail(ERR_SCHEMA_VIOLATION, kind));
        }
    }
    if create {
        fill_defaults(decl, &mut work, today, true);
    }
    for fd in &decl.fields {
        if fd.required && work.field(&fd.name).is_none() {
            return Err(field_fail(
                ERR_SCHEMA_VIOLATION,
                StoreTextKind::FieldRequiredAbsent {
                    field: fd.name.clone(),
                },
            ));
        }
    }
    Ok(work.emit(&decl.names()))
}

fn fill_defaults(decl: &Decl, work: &mut Record, today: &[u8], dynamic: bool) {
    for fd in &decl.fields {
        let Some(def) = &fd.default else { continue };
        if work.field(&fd.name).is_some() {
            continue;
        }
        if def == b"today" {
            if !dynamic {
                continue;
            }
            work.fields
                .push(Field::line(&fd.name, vec![today.to_vec()]));
        } else {
            work.fields.push(Field::line(&fd.name, vec![def.clone()]));
        }
    }
}

/// The record with each absent field's static default filled for a read: never stored.
///
/// # Errors
///
/// Returns `ERR_INVALID_ARGUMENT` when the record bytes are malformed, the message naming the
/// record's line.
pub fn effective(decl: &Decl, rec: &[u8]) -> Result<Vec<u8>, FieldFail> {
    let mut work = records::parse(rec)
        .map_err(|e| StoreTextError::new(ERR_INVALID_ARGUMENT, e.kind).at_line(e.line))?;
    fill_defaults(decl, &mut work, b"", false);
    Ok(work.emit(&decl.names()))
}

/// One violation per field breaking the declaration, in declaration order, then every leftover
/// field: store-fields.awk's conforms. The renderer makes the lines; the rules hold the values.
///
/// # Errors
///
/// Returns the record grammar's failure when the record bytes are malformed; a record that
/// simply breaks the declaration answers `Ok` with the violations, as the shell validator did.
pub fn conforms(decl: &Decl, rec: &[u8]) -> Result<Vec<StoreViolation>, FieldFail> {
    let work = records::parse(rec)
        .map_err(|e| StoreTextError::new(ERR_INVALID_ARGUMENT, e.kind).at_line(e.line))?;
    let mut out = Vec::new();
    for fd in &decl.fields {
        let Some(f) = work.field(&fd.name) else {
            if fd.required {
                out.push(StoreViolation::RequiredAbsent {
                    field: fd.name.clone(),
                });
            }
            continue;
        };
        if fd.block && f.shape != Shape::Block {
            out.push(StoreViolation::LineForBlock {
                field: fd.name.clone(),
            });
            continue;
        }
        if !fd.block && f.shape == Shape::Block {
            out.push(StoreViolation::BlockForLine {
                field: fd.name.clone(),
            });
            continue;
        }
        if fd.block {
            continue;
        }
        if !fd.list && f.values.len() > 1 {
            out.push(StoreViolation::Count {
                field: fd.name.clone(),
                count: f.values.len(),
            });
            continue;
        }
        if let Some((set, text)) = &fd.oneof {
            if let Some(v) = f.values.iter().find(|v| !set.iter().any(|x| x == *v)) {
                out.push(StoreViolation::NotInSet {
                    field: fd.name.clone(),
                    value: v.clone(),
                    set: text.clone(),
                });
            }
        }
    }
    for f in &work.fields {
        if decl.field(&f.name).is_none() {
            out.push(StoreViolation::Leftover {
                field: f.name.clone(),
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(line: &str) -> StoreTextKind {
        let b: Vec<&[u8]> = vec![line.as_bytes()];
        decl_check(&b).unwrap_err().kind
    }

    fn decl() -> Decl {
        Decl::parse(&[
            "what: required block",
            "status: optional line one-of OPEN|PICKED|DROPPED default OPEN",
            "dumped: optional line default today",
            "tags: optional line list",
            "owner: optional line",
        ])
        .unwrap()
    }

    #[test]
    fn every_clause_refuses_with_its_kind_and_values() {
        assert_eq!(
            kind("a:optional line"),
            StoreTextKind::FieldGrammar {
                field: b"a".to_vec()
            }
        );
        assert_eq!(
            kind("1a: required line"),
            StoreTextKind::FieldNameShape {
                field: b"1a".to_vec()
            }
        );
        assert_eq!(
            kind("json: optional line"),
            StoreTextKind::FieldReserved {
                field: b"json".to_vec()
            }
        );
        assert_eq!(
            kind("a: optional"),
            StoreTextKind::FieldShape {
                field: b"a".to_vec(),
                word: b"".to_vec()
            }
        );
        assert_eq!(
            kind("a: optional line one-of"),
            StoreTextKind::FieldOneOfEmpty {
                field: b"a".to_vec()
            }
        );
        assert_eq!(
            kind("a: optional line one-of A||B"),
            StoreTextKind::FieldOneOfValueEmpty {
                field: b"a".to_vec(),
                set: b"A||B".to_vec()
            }
        );
        assert_eq!(
            kind("a: optional line default"),
            StoreTextKind::FieldDefaultEmpty {
                field: b"a".to_vec()
            }
        );
        assert_eq!(
            kind("a: optional block list"),
            StoreTextKind::FieldBlockList {
                field: b"a".to_vec()
            }
        );
        assert_eq!(
            kind("a: optional block one-of X|Y"),
            StoreTextKind::FieldBlockOneOf {
                field: b"a".to_vec()
            }
        );
        assert_eq!(
            kind("a: optional block default X"),
            StoreTextKind::FieldBlockDefault {
                field: b"a".to_vec()
            }
        );
        assert_eq!(
            kind("a: optional line list default X"),
            StoreTextKind::FieldListDefault {
                field: b"a".to_vec()
            }
        );
        assert_eq!(
            kind("a: required line default X"),
            StoreTextKind::FieldRequiredDefault {
                field: b"a".to_vec()
            }
        );
        assert_eq!(
            kind("a: optional line one-of X|Y default today"),
            StoreTextKind::FieldTodayOneOf {
                field: b"a".to_vec()
            }
        );
        assert_eq!(
            kind("a: optional line one-of X|Y default Z"),
            StoreTextKind::FieldDefaultNotInSet {
                field: b"a".to_vec(),
                default: b"Z".to_vec(),
                set: b"X|Y".to_vec()
            }
        );
        assert_eq!(kind(""), StoreTextKind::DeclarationEmpty);
    }

    #[test]
    fn a_write_refuses_with_its_kind_and_values() {
        let d = decl();
        let e = apply(
            &d,
            b"",
            &[Action::Set(b"status".to_vec(), b"OPEN\nX".to_vec())],
            b"",
        )
        .unwrap_err();
        assert_eq!(
            e.kind,
            StoreTextKind::FieldLineNewline {
                field: b"status".to_vec()
            }
        );
        let e = apply(
            &d,
            b"",
            &[Action::Set(b"tags".to_vec(), b"a".to_vec())],
            b"",
        )
        .unwrap_err();
        assert_eq!(
            e.kind,
            StoreTextKind::FieldListSetRefused {
                field: b"tags".to_vec()
            }
        );
        let e = apply(
            &d,
            b"",
            &[
                Action::Add(b"tags".to_vec(), b"a".to_vec()),
                Action::Add(b"tags".to_vec(), b"a".to_vec()),
            ],
            b"",
        )
        .unwrap_err();
        assert_eq!(
            e.kind,
            StoreTextKind::FieldAlreadyHolds {
                field: b"tags".to_vec(),
                value: b"a".to_vec()
            }
        );
        let e = apply(
            &d,
            b"",
            &[Action::Remove(b"tags".to_vec(), b"z".to_vec())],
            b"",
        )
        .unwrap_err();
        assert_eq!(
            e.kind,
            StoreTextKind::FieldHoldsNoItem {
                field: b"tags".to_vec(),
                value: b"z".to_vec()
            }
        );
        let e = apply(
            &d,
            b"",
            &[Action::Set(b"colour".to_vec(), b"red".to_vec())],
            b"",
        )
        .unwrap_err();
        assert_eq!(
            e.kind,
            StoreTextKind::FieldNotDeclared {
                field: b"colour".to_vec()
            }
        );
        assert_eq!(e.code, ERR_SCHEMA_VIOLATION);
        let e = apply(
            &d,
            b"",
            &[Action::Set(b"status".to_vec(), b"MAYBE".to_vec())],
            b"",
        )
        .unwrap_err();
        assert_eq!(
            e.kind,
            StoreTextKind::FieldValueNotInSet {
                field: b"status".to_vec(),
                value: b"MAYBE".to_vec(),
                set: b"OPEN|PICKED|DROPPED".to_vec()
            }
        );
        let e = apply(
            &d,
            b"",
            &[Action::Set(b"status".to_vec(), b"OPEN".to_vec())],
            b"",
        )
        .unwrap_err();
        assert_eq!(
            e.kind,
            StoreTextKind::FieldRequiredAbsent {
                field: b"what".to_vec()
            }
        );
        let old = b"what ::\n  x\nstatus: \"OPEN\"\n";
        let e = apply(&d, old, &[Action::Unset(b"what".to_vec())], b"").unwrap_err();
        assert_eq!(
            e.kind,
            StoreTextKind::FieldRequiredUnset {
                field: b"what".to_vec()
            }
        );
    }

    #[test]
    fn defaults_fill_at_create_and_conforms_names_its_violations() {
        let out = apply(
            &decl(),
            b"",
            &[
                Action::Block(b"what".to_vec(), b"an idea".to_vec()),
                Action::Add(b"tags".to_vec(), b"a".to_vec()),
            ],
            b"2026-09-17",
        )
        .unwrap();
        assert_eq!(
            out,
            b"what ::\n  an idea\nstatus: \"OPEN\"\ndumped: \"2026-09-17\"\ntags: \"a\"\n"
        );
        assert_eq!(
            conforms(&decl(), b"what ::\n  x\ncolour: \"red\"\n").unwrap(),
            vec![StoreViolation::Leftover {
                field: b"colour".to_vec()
            }]
        );
        let req = Decl::parse(&["what: required line", "owner: required line"]).unwrap();
        assert_eq!(
            conforms(&req, b"what: \"x\"\n").unwrap(),
            vec![StoreViolation::RequiredAbsent {
                field: b"owner".to_vec()
            }]
        );
        assert_eq!(
            effective(&decl(), b"what ::\n  x\n").unwrap(),
            b"what ::\n  x\nstatus: \"OPEN\"\n"
        );
    }

    #[test]
    fn a_record_failure_keeps_its_record_kind() {
        let e = apply(&decl(), b"loose\n", &[], b"").unwrap_err();
        assert_eq!(e.kind, StoreTextKind::RecordMalformed { line: 1 });
        assert_eq!(e.line, 1);
    }
}
