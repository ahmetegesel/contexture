//! The field declaration check: every line of a container's field declaration, as the
//! module library's fields_decl_check answers it.

use crate::fail::Refusal;
use crate::records::{self, Field, Record, Shape};
use crate::sys::q;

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

pub const GRAMMAR: &str =
    "a field line is <name>: <required|optional> <line|block> [list] [one-of <A|B|...>] [default <value>]";

pub fn reserved(name: &[u8]) -> bool {
    RESERVED.iter().any(|r| name == r.as_bytes())
        || RESERVED_PREFIXES
            .iter()
            .any(|p| name.starts_with(p.as_bytes()))
}

fn reserved_list() -> String {
    let mut s = RESERVED.join(", ");
    for p in RESERVED_PREFIXES {
        s.push_str(", any name starting with ");
        s.push_str(p);
    }
    s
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
    crate::sys::find(s, t).map_or(0, |i| i + 1)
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

/// Every field line checked in order: `Ok(())`, or the first malformed line.
///
/// # Errors
///
/// Returns the first refused line as the storage carrier: its `line` set, its code
/// `ERR_INVALID_ARGUMENT`, and the validator's message in the declaration grammar.
pub fn decl_check(lines: &[&[u8]]) -> Result<(), Refusal> {
    let mut declared: Vec<&[u8]> = Vec::new();
    for (i0, &l) in lines.iter().enumerate() {
        let i = i0 + 1;
        let fail = |m: Vec<u8>| Err(Refusal::new(1, "ERR_INVALID_ARGUMENT", &m).at_line(i));
        let ln = i.to_string();
        let ln = ln.as_bytes();
        if l.contains(&b'\r') {
            return fail(q(&[b"declaration line ", ln, b" holds a carriage return"]));
        }
        if std::str::from_utf8(l).is_err() {
            return fail(q(&[b"declaration line ", ln, b" is not valid UTF-8"]));
        }
        if l.is_empty() {
            return fail(q(&[b"declaration line ", ln, b" is empty"]));
        }
        let c = index(l, b":");
        if c < 2 {
            return fail(q(&[b"declaration line ", ln, b": ", GRAMMAR.as_bytes()]));
        }
        let name = &l[..c - 1];
        let field = |m: &[&[u8]]| {
            let mut v = q(&[b"field '", name, b"': "]);
            v.extend_from_slice(&m.concat());
            v
        };
        if !name_ok(name) {
            return fail(field(&[b"a field name is lowercase letters, digits, underscore, and dash, starting with a letter"]));
        }
        if reserved(name) {
            return fail(field(&[
                b"the name is reserved (",
                reserved_list().as_bytes(),
                b")",
            ]));
        }
        if declared.contains(&name) {
            return fail(field(&[b"declared twice"]));
        }
        if l.last() == Some(&b' ') {
            return fail(field(&[b"the line ends with a blank"]));
        }
        if index(l, b"  ") > 0 {
            return fail(field(&[b"the line holds a doubled blank"]));
        }
        let mut rest: &[u8] = &l[c..];
        if rest.first() != Some(&b' ') {
            return fail(field(&[GRAMMAR.as_bytes()]));
        }
        rest = ltrim(rest);
        let w = word(rest);
        rest = ltrim(&rest[w.len()..]);
        if w != b"required" && w != b"optional" {
            return fail(field(&[
                b"the presence clause is required or optional, not '",
                w,
                b"'",
            ]));
        }
        let required = w == b"required";
        let w = word(rest);
        rest = ltrim(&rest[w.len()..]);
        if w != b"line" && w != b"block" {
            return fail(field(&[
                b"the shape clause is line or block, not '",
                w,
                b"'",
            ]));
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
                return fail(field(&[b"the one-of clause names no value"]));
            }
            for v in set.split(|&c| c == b'|') {
                if v.is_empty() {
                    return fail(field(&[
                        b"the one-of set '",
                        &set,
                        b"' holds an empty value",
                    ]));
                }
                for w in v.split(|&c| c == b' ').skip(1) {
                    if w == b"list" || w == b"one-of" {
                        return fail(field(&[
                            b"a clause after one-of ('",
                            w,
                            b"'): only a default may follow the one-of set",
                        ]));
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
                return fail(field(&[b"the default clause takes a value"]));
            }
            hasdef = true;
            leftover = &[];
        }
        if !leftover.is_empty() {
            return fail(field(&[
                b"unknown clause '",
                leftover,
                b"' (",
                GRAMMAR.as_bytes(),
                b")",
            ]));
        }
        if block && list {
            return fail(field(&[
                b"a block field cannot be a list (no write form adds a block item)",
            ]));
        }
        if block && hasset {
            return fail(field(&[b"a block field takes no one-of set"]));
        }
        if block && hasdef {
            return fail(field(&[b"a block field takes no default"]));
        }
        if list && hasdef {
            return fail(field(&[b"a list field takes no default"]));
        }
        if hasdef && required {
            return fail(field(&[
                b"a required field takes no default (a default fills an absent optional field)",
            ]));
        }
        if hasdef && hasset && def == b"today" {
            return fail(field(&[b"a today default cannot satisfy a one-of set"]));
        }
        if hasdef && hasset && !oneof.contains(&def) {
            return fail(field(&[b"the default '", &def, b"' is not one of ", &set]));
        }
        declared.push(name);
    }
    Ok(())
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
    pub fn parse<S: AsRef<[u8]>>(lines: &[S]) -> Result<Decl, Refusal> {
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

/// A refused field operation is the storage carrier: the code and the message the caller's
/// label frames, so a field refusal and a storage refusal are one type.
pub type FieldFail = Refusal;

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

fn fail(code: &'static str, m: &[&[u8]]) -> FieldFail {
    Refusal::new(1, code, &m.concat())
}

fn field_fail(code: &'static str, f: &[u8], m: &[&[u8]]) -> FieldFail {
    let mut msg = q(&[b"field '", f, b"': "]);
    msg.extend_from_slice(&m.concat());
    Refusal::new(1, code, &msg)
}

/// A field refusal whose message continues the field name without a colon, as the shape and
/// list checks read.
fn bare_fail(code: &'static str, f: &[u8], m: &[&[u8]]) -> FieldFail {
    let mut msg = q(&[b"field '", f, b"' "]);
    msg.extend_from_slice(&m.concat());
    Refusal::new(1, code, &msg)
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
        .map_err(|e| fail("ERR_INVALID_ARGUMENT", &[&records::malformed_message(&e)]))?;

    for (i, a) in actions.iter().enumerate() {
        let f = a.field();
        if f.is_empty() {
            return Err(fail(
                "ERR_INVALID_ARGUMENT",
                &[
                    b"action line ",
                    (i + 1).to_string().as_bytes(),
                    b" is malformed",
                ],
            ));
        }
    }
    for a in actions {
        match a {
            Action::Unset(_) => {}
            Action::Set(_, v) | Action::Add(_, v) | Action::Remove(_, v) => {
                if !records::utf8_ok(v) {
                    return Err(field_fail(
                        "ERR_INVALID_ARGUMENT",
                        a.field(),
                        &[b"the value is not valid UTF-8"],
                    ));
                }
                if v.contains(&b'\n') || v.contains(&b'\r') {
                    return Err(field_fail(
                        "ERR_INVALID_ARGUMENT",
                        a.field(),
                        &[b"a line value holds a newline or a carriage return"],
                    ));
                }
            }
            Action::Block(_, v) => {
                if v.contains(&0) {
                    return Err(field_fail(
                        "ERR_INVALID_ARGUMENT",
                        a.field(),
                        &[b"the block body holds a NUL byte"],
                    ));
                }
                if !records::utf8_ok(v) {
                    return Err(field_fail(
                        "ERR_INVALID_ARGUMENT",
                        a.field(),
                        &[b"the value is not valid UTF-8"],
                    ));
                }
                if v.contains(&b'\r') {
                    return Err(field_fail(
                        "ERR_INVALID_ARGUMENT",
                        a.field(),
                        &[b"the block body holds a carriage return"],
                    ));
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
            return Err(field_fail(
                "ERR_INVALID_ARGUMENT",
                a.field(),
                &[b"an empty value (unset removes a field)"],
            ));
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
        return Err(bare_fail("ERR_SCHEMA_VIOLATION", f, &[b"is not declared"]));
    }
    for a in actions {
        if let (Some(fd), Action::Set(_, v) | Action::Add(_, v)) = (decl.field(a.field()), a) {
            if let Some((set, text)) = &fd.oneof {
                if !set.iter().any(|x| x == v) {
                    return Err(field_fail(
                        "ERR_SCHEMA_VIOLATION",
                        a.field(),
                        &[b"'", v, b"' is not one of ", text],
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
            return Err(bare_fail(
                "ERR_INVALID_ARGUMENT",
                f,
                &[b"is a line field, not a block"],
            ));
        }
        if !matches!(a, Action::Block(_, _)) && fd.block {
            return Err(bare_fail(
                "ERR_INVALID_ARGUMENT",
                f,
                &[b"is a block field: its value comes as a block"],
            ));
        }
        if matches!(a, Action::Set(_, _)) && fd.list {
            return Err(bare_fail(
                "ERR_INVALID_ARGUMENT",
                f,
                &[b"is a list: add or remove its items"],
            ));
        }
        if matches!(a, Action::Add(_, _) | Action::Remove(_, _)) && !fd.list {
            return Err(bare_fail(
                "ERR_INVALID_ARGUMENT",
                f,
                &[b"is single: set its value"],
            ));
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
                        return Err(bare_fail(
                            "ERR_INVALID_ARGUMENT",
                            &f,
                            &[b"already holds '", v, b"'"],
                        ));
                    }
                    fd.values.push(v.clone());
                }
                _ => work.fields.push(Field::line(&f, vec![v.clone()])),
            },
            Action::Remove(_, v) => {
                let Some(fd) = work.field_mut(&f).filter(|fd| fd.shape == Shape::Line) else {
                    return Err(bare_fail(
                        "ERR_INVALID_ARGUMENT",
                        &f,
                        &[b"holds no item '", v, b"'"],
                    ));
                };
                let Some(j) = fd.values.iter().position(|x| x == v) else {
                    return Err(bare_fail(
                        "ERR_INVALID_ARGUMENT",
                        &f,
                        &[b"holds no item '", v, b"'"],
                    ));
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
            let how = if actions
                .iter()
                .any(|a| matches!(a, Action::Unset(f) if f == &fd.name))
            {
                "unset"
            } else {
                "remove"
            };
            return Err(bare_fail(
                "ERR_SCHEMA_VIOLATION",
                &fd.name,
                &[b"is required: ", how.as_bytes(), b" would leave it absent"],
            ));
        }
    }
    if create {
        fill_defaults(decl, &mut work, today, true);
    }
    for fd in &decl.fields {
        if fd.required && work.field(&fd.name).is_none() {
            return Err(bare_fail(
                "ERR_SCHEMA_VIOLATION",
                &fd.name,
                &[b"is required and absent"],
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
        .map_err(|e| fail("ERR_INVALID_ARGUMENT", &[&records::malformed_message(&e)]))?;
    fill_defaults(decl, &mut work, b"", false);
    Ok(work.emit(&decl.names()))
}

/// One line per field breaking the declaration, rc 1 when any: store-fields.awk's conforms.
///
/// # Errors
///
/// Returns `ERR_INVALID_ARGUMENT` when the record bytes are malformed; a record that simply
/// breaks the declaration answers `Ok` with the breaking lines, as the shell validator does.
pub fn conforms(decl: &Decl, rec: &[u8]) -> Result<Vec<u8>, FieldFail> {
    let work = records::parse(rec)
        .map_err(|e| fail("ERR_INVALID_ARGUMENT", &[&records::malformed_message(&e)]))?;
    let mut out = Vec::new();
    for fd in &decl.fields {
        let Some(f) = work.field(&fd.name) else {
            if fd.required {
                out.extend_from_slice(&q(&[&fd.name, b": required and absent\n"]));
            }
            continue;
        };
        if fd.block && f.shape != Shape::Block {
            out.extend_from_slice(&q(&[
                &fd.name,
                b": stored as a line where a block is declared\n",
            ]));
            continue;
        }
        if !fd.block && f.shape == Shape::Block {
            out.extend_from_slice(&q(&[
                &fd.name,
                b": stored as a block where a line is declared\n",
            ]));
            continue;
        }
        if fd.block {
            continue;
        }
        if !fd.list && f.values.len() > 1 {
            out.extend_from_slice(&q(&[
                &fd.name,
                b": holds ",
                f.values.len().to_string().as_bytes(),
                b" values where one is declared\n",
            ]));
            continue;
        }
        if let Some((set, text)) = &fd.oneof {
            if let Some(v) = f.values.iter().find(|v| !set.iter().any(|x| x == *v)) {
                out.extend_from_slice(&q(&[&fd.name, b": '", v, b"' is not one of ", text, b"\n"]));
            }
        }
    }
    for f in &work.fields {
        if decl.field(&f.name).is_none() {
            out.extend_from_slice(&q(&[&f.name, b": not declared (a leftover field)\n"]));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(lines: &[&str]) -> Result<(), (usize, String)> {
        let b: Vec<&[u8]> = lines.iter().map(|l| l.as_bytes()).collect();
        decl_check(&b).map_err(|r| (r.line, String::from_utf8(r.message).unwrap()))
    }

    fn refused(lines: &[&str]) -> String {
        check(lines).unwrap_err().1
    }

    #[test]
    fn accepts_every_clause_in_order() {
        assert_eq!(
            check(&[
                "title: required line",
                "body: optional block",
                "tags: optional line list",
                "status: required line one-of OPEN|PICKED|DROPPED",
                "kind: optional line one-of a b|c default a b",
                "when: optional line default today",
                "note: optional line default some words here",
            ]),
            Ok(())
        );
    }

    #[test]
    fn refuses_the_line_shape() {
        assert_eq!(
            check(&["a: required line", "b\r: optional line"]),
            Err((2, "declaration line 2 holds a carriage return".into()))
        );
        assert_eq!(
            refused(&["a: required l\u{e9}ne\u{0}"]).as_str(),
            "field 'a': the shape clause is line or block, not 'l\u{e9}ne\u{0}'"
        );
        assert_eq!(check(&[""]), Err((1, "declaration line 1 is empty".into())));
        assert_eq!(refused(&[":x"]), format!("declaration line 1: {GRAMMAR}"));
        assert_eq!(
            refused(&["nocolon"]),
            format!("declaration line 1: {GRAMMAR}")
        );
        assert_eq!(
            refused(&["a:required line"]),
            format!("field 'a': {GRAMMAR}")
        );
        assert_eq!(
            refused(&["a: required line "]),
            "field 'a': the line ends with a blank"
        );
        assert_eq!(
            refused(&["a: required  line"]),
            "field 'a': the line holds a doubled blank"
        );
        let bad = decl_check(&[&b"a: required \xff"[..]]).unwrap_err();
        assert_eq!(bad.message, b"declaration line 1 is not valid UTF-8");
    }

    #[test]
    fn refuses_names() {
        assert!(refused(&["A: required line"]).ends_with("starting with a letter"));
        assert!(refused(&["1a: required line"]).starts_with("field '1a': a field name"));
        assert_eq!(
            refused(&["id: required line"]),
            "field 'id': the name is reserved (json, limit, type, mode, container, id, ref, unset, stdin, any name starting with add-, any name starting with remove-)"
        );
        assert!(refused(&["add-x: required line"]).contains("the name is reserved"));
        assert_eq!(
            check(&["a: required line", "a: optional line"]),
            Err((2, "field 'a': declared twice".into()))
        );
    }

    #[test]
    fn refuses_clauses() {
        assert_eq!(
            refused(&["a: maybe line"]),
            "field 'a': the presence clause is required or optional, not 'maybe'"
        );
        assert_eq!(
            refused(&["a: required text"]),
            "field 'a': the shape clause is line or block, not 'text'"
        );
        assert_eq!(
            refused(&["a: required"]),
            "field 'a': the shape clause is line or block, not ''"
        );
        assert_eq!(
            refused(&["a: optional line one-of"]),
            "field 'a': the one-of clause names no value"
        );
        assert_eq!(
            refused(&["a: optional line one-of A||B"]),
            "field 'a': the one-of set 'A||B' holds an empty value"
        );
        assert_eq!(
            refused(&["a: optional line one-of A list"]),
            "field 'a': a clause after one-of ('list'): only a default may follow the one-of set"
        );
        assert_eq!(
            refused(&["a: optional line default"]),
            "field 'a': the default clause takes a value"
        );
        assert_eq!(
            refused(&["a: optional line extra"]),
            format!("field 'a': unknown clause 'extra' ({GRAMMAR})")
        );
        assert_eq!(
            refused(&["a: optional block list"]),
            "field 'a': a block field cannot be a list (no write form adds a block item)"
        );
        assert_eq!(
            refused(&["a: optional block one-of X"]),
            "field 'a': a block field takes no one-of set"
        );
        assert_eq!(
            refused(&["a: optional block default x"]),
            "field 'a': a block field takes no default"
        );
        assert_eq!(
            refused(&["a: optional line list default x"]),
            "field 'a': a list field takes no default"
        );
        assert_eq!(
            refused(&["a: required line default x"]),
            "field 'a': a required field takes no default (a default fills an absent optional field)"
        );
        assert_eq!(
            refused(&["a: optional line one-of X|today default today"]),
            "field 'a': a today default cannot satisfy a one-of set"
        );
        assert_eq!(
            refused(&["a: optional line one-of X|Y default Z"]),
            "field 'a': the default 'Z' is not one of X|Y"
        );
    }

    #[test]
    fn substr_clamps_as_awk() {
        assert_eq!(substr(b"abc", 2, None), b"bc");
        assert_eq!(substr(b"abc", 2, Some(-1)), b"");
        assert_eq!(substr(b"abc", 0, Some(2)), b"a");
        assert_eq!(substr(b"abc", 5, None), b"");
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

    fn err(r: Result<Vec<u8>, FieldFail>) -> String {
        let f = r.unwrap_err();
        format!("{}: {}", f.code, String::from_utf8_lossy(&f.message))
    }

    #[test]
    fn a_create_fills_defaults_and_keeps_the_declaration_order() {
        let out = apply(
            &decl(),
            b"",
            &[
                Action::Block(b"what".to_vec(), b"an idea\n\nwith a blank line".to_vec()),
                Action::Add(b"tags".to_vec(), b"a".to_vec()),
                Action::Add(b"tags".to_vec(), b"b".to_vec()),
            ],
            b"2026-09-17",
        )
        .unwrap();
        assert_eq!(out, b"what ::\n  an idea\n  \n  with a blank line\nstatus: \"OPEN\"\ndumped: \"2026-09-17\"\ntags: \"a\"\ntags: \"b\"\n");
    }

    #[test]
    fn a_write_refuses_in_the_script_order() {
        let d = decl();
        assert_eq!(
            err(apply(&d, b"", &[Action::Set(b"status".to_vec(), b"OPEN\nX".to_vec())], b"")),
            "ERR_INVALID_ARGUMENT: field 'status': a line value holds a newline or a carriage return"
        );
        assert_eq!(
            err(apply(
                &d,
                b"",
                &[Action::Set(b"tags".to_vec(), b"a".to_vec())],
                b""
            )),
            "ERR_INVALID_ARGUMENT: field 'tags' is a list: add or remove its items"
        );
        assert_eq!(
            err(apply(
                &d,
                b"",
                &[
                    Action::Add(b"tags".to_vec(), b"a".to_vec()),
                    Action::Add(b"tags".to_vec(), b"a".to_vec())
                ],
                b""
            )),
            "ERR_INVALID_ARGUMENT: field 'tags' already holds 'a'"
        );
        assert_eq!(
            err(apply(
                &d,
                b"",
                &[Action::Remove(b"tags".to_vec(), b"z".to_vec())],
                b""
            )),
            "ERR_INVALID_ARGUMENT: field 'tags' holds no item 'z'"
        );
        assert_eq!(
            err(apply(
                &d,
                b"",
                &[Action::Set(b"colour".to_vec(), b"red".to_vec())],
                b""
            )),
            "ERR_SCHEMA_VIOLATION: field 'colour' is not declared"
        );
        assert_eq!(
            err(apply(
                &d,
                b"",
                &[Action::Set(b"status".to_vec(), b"MAYBE".to_vec())],
                b""
            )),
            "ERR_SCHEMA_VIOLATION: field 'status': 'MAYBE' is not one of OPEN|PICKED|DROPPED"
        );
        assert_eq!(
            err(apply(
                &d,
                b"",
                &[Action::Set(b"status".to_vec(), b"OPEN".to_vec())],
                b""
            )),
            "ERR_SCHEMA_VIOLATION: field 'what' is required and absent"
        );
        let old = b"what ::\n  x\nstatus: \"OPEN\"\n";
        assert_eq!(
            err(apply(&d, old, &[Action::Unset(b"what".to_vec())], b"")),
            "ERR_SCHEMA_VIOLATION: field 'what' is required: unset would leave it absent"
        );
    }

    #[test]
    fn a_block_body_holding_a_nul_refuses() {
        let d = decl();
        assert_eq!(
            err(apply(
                &d,
                b"",
                &[Action::Block(b"what".to_vec(), b"a\0b".to_vec())],
                b""
            )),
            "ERR_INVALID_ARGUMENT: field 'what': the block body holds a NUL byte"
        );
    }

    #[test]
    fn effective_fills_static_defaults_only_and_conforms_names_the_breaks() {
        let d = decl();
        let old = b"what ::\n  x\ntags: \"a\"\ntags: \"b\"\nowner: \"me\"\n";
        assert_eq!(
            effective(&d, old).unwrap(),
            b"what ::\n  x\nstatus: \"OPEN\"\ntags: \"a\"\ntags: \"b\"\nowner: \"me\"\n"
        );
        assert_eq!(
            conforms(&d, b"what ::\n  x\ncolour: \"red\"\n").unwrap(),
            b"colour: not declared (a leftover field)\n".to_vec()
        );
        let req = Decl::parse(&["what: required line", "owner: required line"]).unwrap();
        assert_eq!(
            conforms(&req, b"what: \"x\"\n").unwrap(),
            b"owner: required and absent\n".to_vec()
        );
    }
}
