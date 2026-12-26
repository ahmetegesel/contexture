//! The field declaration check: every line of a container's field declaration, as the
//! module library's fields_decl_check answers it. The rules live here; a refused line is a kind
//! the renderer turns into today's sentence.

use super::error::{StoreTextError, StoreTextKind, StoreViolation};
use super::record::{self as records, Field, Record, Shape};
use crate::contract::{Code, ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION};
use crate::record_write::mechanical::Change;

/// The field validator's code for a write that breaks a container's declaration, the store
/// grammar's own, outside the core code table.
pub const ERR_SCHEMA_VIOLATION: Code = Code::new(b"ERR_SCHEMA_VIOLATION");

/// No declared field name is reserved for the record grammar: the former command-line words
/// (`json`, `limit`, `type`, `mode`, `container`, `id`, `ref`, `unset`, `stdin`) may be declared
/// field names, as the docs declarations declare `id`, `type`, and `ref`. Mechanical underscore
/// names stay refused by `name_ok`, and the `add-`/`remove-` prefixes stay reserved by
/// [`RESERVED_PREFIXES`]. A declaration declaring `ref` treats the first `ref` value as its
/// declared field and later `ref` lines as built-in references in canonical declared-then-built-in
/// order; `ref` must be declared required and not a list, so an optional or list `ref` is refused
/// because an absent optional one would let the write plan put the first built-in reference in
/// its place and a list one cannot split a list field from the built-in lines.
pub const RESERVED: [&str; 0] = [];
pub const RESERVED_PREFIXES: [&str; 2] = ["add-", "remove-"];

/// The declared field names whose values are references (table 1 open question 8): the shared
/// write plan checks their shape and walks their targets when a write adds or changes them, in
/// addition to the built-in `ref` lines. The declared `ref` field itself is not here: docs'
/// `see_also` declares `ref` as a shown string, not an address.
pub const REFERENCE_FIELDS: [&str; 10] = [
    "part_of",
    "about",
    "settled_in",
    "digests",
    "finding",
    "read_at",
    "successor",
    "child",
    "ref_units",
    "handed_from",
];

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

fn rtrim(s: &[u8]) -> &[u8] {
    let n = s.iter().rposition(|&c| c != b' ').map_or(0, |i| i + 1);
    &s[..n]
}

/// A trailing `never` clause on a field line: the field never changes. Returns whether the clause
/// was present and leaves the rest of the clauses without it.
fn strip_trailing_never(rest: &mut &[u8]) -> bool {
    if *rest == b"never" {
        *rest = &[];
        return true;
    }
    if rest.ends_with(b" never") {
        *rest = &rest[..rest.len() - 6];
        return true;
    }
    false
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
        if name == b"ref" && (list || !required) {
            return field(StoreTextKind::FieldGrammar {
                field: name.to_vec(),
            });
        }
        strip_trailing_never(&mut rest);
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
    /// The trailing word `never`: the field never changes after birth.
    pub never: bool,
}

/// One listed status move of a declaration: `act from <statuses|none> to <statuses> [needs a, b]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Move {
    pub name: Vec<u8>,
    /// Creating move: `from none`.
    pub create: bool,
    /// The statuses it may start from; empty when creating.
    pub from: Vec<Vec<u8>>,
    /// The statuses it ends in (alternatives joined by `|`).
    pub to: Vec<Vec<u8>>,
    /// The fields or update facts (`how`, `why`) the move needs.
    pub needs: Vec<Vec<u8>>,
}

/// What a declaration says about removing a record of its container: never removed, removed with
/// the name retired (the default when the declaration says nothing more), or removed with the
/// name free again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RemovalRule {
    #[default]
    Retired,
    Never,
    Free,
}

impl RemovalRule {
    /// The rule a declaration's optional remove line names: absent is retired, `never` is never
    /// removed, and `free` is removed with the name free again; any other word is `None`.
    pub fn from_word(word: Option<&[u8]>) -> Option<RemovalRule> {
        match word {
            None => Some(RemovalRule::Retired),
            Some(b"never") => Some(RemovalRule::Never),
            Some(b"free") => Some(RemovalRule::Free),
            Some(_) => None,
        }
    }

    /// The word the declaration line carries, `None` when the line is absent (retired).
    pub fn word(self) -> Option<&'static [u8]> {
        match self {
            RemovalRule::Retired => None,
            RemovalRule::Never => Some(b"never"),
            RemovalRule::Free => Some(b"free"),
        }
    }
}

/// A container's declaration: its field lines, its status moves, and what it says about removing
/// a record of the container.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Decl {
    /// The container's name when known, so a rule refusal can name it.
    pub container: Vec<u8>,
    pub fields: Vec<FieldDecl>,
    pub moves: Vec<Move>,
    /// The declaration's one line about removal: absent means retired.
    pub removal: RemovalRule,
}

impl Decl {
    /// The declaration read after its every field line is checked; the checks and their messages
    /// are `decl_check`'s, so a malformed line refuses before the clauses are read.
    ///
    /// # Errors
    ///
    /// Returns the first malformed declaration line as the storage carrier, exactly as
    /// [`decl_check`] does.
    pub fn parse<S: AsRef<[u8]>>(lines: &[S]) -> Result<Decl, StoreTextError> {
        let refs: Vec<&[u8]> = lines.iter().map(|l| l.as_ref()).collect();
        decl_check(&refs)?;
        let fields = refs.iter().map(|l| read_line(l)).collect();
        Ok(Decl {
            container: Vec::new(),
            fields,
            moves: Vec::new(),
            removal: RemovalRule::Retired,
        })
    }

    /// A declaration read from its field lines, its move lines, and its optional remove line.
    ///
    /// # Errors
    ///
    /// Returns the first malformed field or move line, or a remove line other than `never` or
    /// `free`, as the shared grammar's carrier with code `ERR_INVALID_ARGUMENT`.
    pub fn parse_declaration<S: AsRef<[u8]>>(
        field_lines: &[S],
        move_lines: &[S],
        remove: Option<&[u8]>,
    ) -> Result<Decl, StoreTextError> {
        let frefs: Vec<&[u8]> = field_lines.iter().map(|l| l.as_ref()).collect();
        decl_check(&frefs)?;
        let mrefs: Vec<&[u8]> = move_lines.iter().map(|l| l.as_ref()).collect();
        moves_check(&mrefs)?;
        let Some(removal) = RemovalRule::from_word(remove) else {
            return Err(StoreTextError::new(
                ERR_INVALID_ARGUMENT,
                StoreTextKind::DeclarationRemove {
                    value: remove.unwrap_or(b"").to_vec(),
                },
            ));
        };
        let fields = frefs.iter().map(|l| read_line(l)).collect();
        let mut moves = Vec::with_capacity(mrefs.len());
        for l in &mrefs {
            moves.push(parse_move(l)?);
        }
        Ok(Decl {
            container: Vec::new(),
            fields,
            moves,
            removal,
        })
    }

    /// Whether the declaration states that a record of this container is never removed.
    pub fn remove_never(&self) -> bool {
        self.removal == RemovalRule::Never
    }

    /// Whether the declaration states that a removed record's name is free again.
    pub fn names_free(&self) -> bool {
        self.removal == RemovalRule::Free
    }

    /// The same declaration naming its container, so a rule refusal carries its name.
    pub fn with_container(mut self, container: &[u8]) -> Decl {
        self.container = container.to_vec();
        self
    }

    pub fn field(&self, name: &[u8]) -> Option<&FieldDecl> {
        self.fields.iter().find(|f| f.name == name)
    }

    /// Whether the declaration declares the built-in `ref` word as a field of its own: the first
    /// `ref` line of a stored record is then that declared field's value and every later `ref`
    /// line is a built-in reference line.
    pub fn declares_ref(&self) -> bool {
        self.field(b"ref").is_some()
    }

    /// How many leading `ref` values belong to a declared `ref` field: one when the declaration
    /// declares `ref`, none otherwise.
    pub fn declared_ref_count(&self) -> usize {
        usize::from(self.declares_ref())
    }

    /// The reference-valued declared fields this declaration declares, in declaration order
    /// ([`REFERENCE_FIELDS`]): the names the shared write plan checks and walks when a write adds
    /// or changes them.
    pub fn reference_fields(&self) -> Vec<Vec<u8>> {
        self.fields
            .iter()
            .filter(|f| {
                REFERENCE_FIELDS
                    .iter()
                    .any(|name| f.name == name.as_bytes())
            })
            .map(|f| f.name.clone())
            .collect()
    }

    /// The declared names in declaration order, owned for the emitter.
    pub fn names(&self) -> Vec<Vec<u8>> {
        self.fields.iter().map(|f| f.name.clone()).collect()
    }

    /// Every status value the moves name (every from and to status except `none`).
    pub fn status_values(&self) -> Vec<Vec<u8>> {
        let mut out: Vec<Vec<u8>> = Vec::new();
        for m in &self.moves {
            for s in m.from.iter().chain(m.to.iter()) {
                if !out.contains(s) {
                    out.push(s.clone());
                }
            }
        }
        out
    }

    /// The declared fields that hold statuses: a field whose one-of set names any status the
    /// moves mention (the table's "a field named in the moves is a status").
    pub fn status_fields(&self) -> Vec<Vec<u8>> {
        let values = self.status_values();
        self.fields
            .iter()
            .filter(|f| {
                f.oneof
                    .as_ref()
                    .is_some_and(|(set, _)| set.iter().any(|v| values.contains(v)))
            })
            .map(|f| f.name.clone())
            .collect()
    }
}

fn find_sub(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return None;
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

fn status_token_ok(s: &[u8]) -> bool {
    !s.is_empty()
        && s.iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
}

fn parse_statuses(text: &[u8], allow_none: bool) -> Option<(bool, Vec<Vec<u8>>)> {
    let mut out = Vec::new();
    let mut create = false;
    for part in text.split(|&c| c == b'|') {
        let v = rtrim(part);
        if v.is_empty() || v != part {
            return None;
        }
        if v == b"none" {
            if !allow_none || !out.is_empty() || text.contains(&b'|') {
                return None;
            }
            create = true;
            continue;
        }
        if !status_token_ok(v) {
            return None;
        }
        if out.iter().any(|x| x == v) {
            return None;
        }
        out.push(v.to_vec());
    }
    if out.is_empty() && !create {
        return None;
    }
    Some((create, out))
}

/// One move line read and checked: `act from <statuses|none> to <statuses> [needs a, b]`.
///
/// # Errors
///
/// Returns `ERR_INVALID_ARGUMENT` with `MoveGrammar { line: 0 }` when the line fails the grammar.
pub fn parse_move(line: &[u8]) -> Result<Move, StoreTextError> {
    let bad = || StoreTextError::new(ERR_INVALID_ARGUMENT, StoreTextKind::MoveGrammar { line: 0 });
    let pos = find_sub(line, b" from ").ok_or_else(bad)?;
    let name = rtrim(&line[..pos]);
    if name.is_empty()
        || name.first() == Some(&b' ')
        || name.iter().any(|&c| c < 0x20 || c == 0x7f)
        || name.windows(2).any(|w| w == b"  ")
    {
        return Err(bad());
    }
    let rest = &line[pos + 6..];
    let pos2 = find_sub(rest, b" to ").ok_or_else(bad)?;
    let from_txt = &rest[..pos2];
    let rest2 = &rest[pos2 + 4..];
    let (to_txt, needs_txt) = match find_sub(rest2, b" needs ") {
        Some(p) => {
            let n = rtrim(&rest2[p + 7..]);
            if n.is_empty() {
                return Err(bad());
            }
            (&rest2[..p], n)
        }
        None => (rest2, &b""[..]),
    };
    let (create, from) = parse_statuses(from_txt, true).ok_or_else(bad)?;
    let (to_create, to) = parse_statuses(to_txt, false).ok_or_else(bad)?;
    if to_create {
        return Err(bad());
    }
    let mut needs = Vec::new();
    if !needs_txt.is_empty() {
        for part in needs_txt.split(|&c| c == b',') {
            let v = rtrim(ltrim(part));
            if v.is_empty() {
                return Err(bad());
            }
            if v != b"how" && v != b"why" && !name_ok(v) {
                return Err(bad());
            }
            if needs.iter().any(|x| x == v) {
                return Err(bad());
            }
            needs.push(v.to_vec());
        }
    }
    Ok(Move {
        name: name.to_vec(),
        create,
        from,
        to,
        needs,
    })
}

/// Every move line checked in order: `Ok(())`, or the first malformed line's kind with its line.
///
/// # Errors
///
/// Returns the first refused move line as `ERR_INVALID_ARGUMENT` with its line set.
pub fn moves_check(lines: &[&[u8]]) -> Result<(), StoreTextError> {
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
        if let Err(mut e) = parse_move(l) {
            e.kind = StoreTextKind::MoveGrammar { line: i };
            return Err(e.at_line(i));
        }
    }
    Ok(())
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
    let mut rest_slice = rest.as_slice();
    let never = strip_trailing_never(&mut rest_slice);
    let rest = rest_slice;
    let mut oneof = None;
    let mut def = None;
    let mut default_tail: Vec<u8> = Vec::new();
    if word(rest) == b"one-of" {
        let mut s = rest.get(6..).unwrap_or_default().to_vec();
        s.push(b' ');
        let p = index(&s, b" default ") as i64;
        let set: Vec<u8>;
        if p > 0 {
            set = substr(&s, 2, Some(p - 2)).to_vec();
            let r = substr(&s, p + 1, None);
            default_tail = substr(r, 1, Some(r.len() as i64 - 1)).to_vec();
        } else {
            set = substr(&s, 2, Some(s.len() as i64 - 2)).to_vec();
        }
        oneof = Some((set.split(|&c| c == b'|').map(|v| v.to_vec()).collect(), set));
    } else {
        default_tail = rest.to_vec();
    }
    if word(&default_tail) == b"default" {
        def = Some(default_tail.get(8..).unwrap_or_default().to_vec());
    }
    FieldDecl {
        name,
        required,
        block,
        list,
        oneof,
        default: def,
        never,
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

/// The update facts a write carries: how it changed (`changed` or `wrong`) and its why. A move
/// whose `needs` names `how` or `why` checks them here; `how` lands `_change` and `why` goes on
/// the trace when the shared write path fills them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangeFacts<'a> {
    pub how: Option<Change>,
    pub why: Option<&'a [u8]>,
}

/// Apply a write's actions to the old record (empty means create) with no update facts.
///
/// # Errors
///
/// As [`apply_with`].
pub fn apply(
    decl: &Decl,
    old: &[u8],
    actions: &[Action],
    today: &[u8],
) -> Result<Vec<u8>, FieldFail> {
    apply_with(decl, old, actions, today, ChangeFacts::default())
}

/// Apply a write's actions to the old record (empty means create), returning the canonical
/// record: store-fields.awk's apply, its checks in the same order, then the three declaration
/// rules: a `never` field never changes, a status changes only along a listed move with its needed
/// fields and facts present, and `remove: "never"` is checked by [`removal_check`].
///
/// # Errors
///
/// Returns `ERR_INVALID_ARGUMENT` for a malformed old record, action, or value, and
/// `ERR_SCHEMA_VIOLATION` or `ERR_INVALID_TRANSITION` for an action the declaration refuses; the
/// carrier's kind names the values the renderer prints.
pub fn apply_with(
    decl: &Decl,
    old: &[u8],
    actions: &[Action],
    today: &[u8],
    facts: ChangeFacts<'_>,
) -> Result<Vec<u8>, FieldFail> {
    let create = old.is_empty();
    let mut work = records::parse(old)
        .map_err(|e| StoreTextError::new(ERR_INVALID_ARGUMENT, e.kind).at_line(e.line))?;
    let old_rec = work.clone();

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
        let kind = if decl.container.is_empty() {
            StoreTextKind::FieldNotDeclared { field: f.to_vec() }
        } else {
            StoreTextKind::FieldNotDeclaredInContainer {
                field: f.to_vec(),
                container: decl.container.clone(),
            }
        };
        return Err(field_fail(ERR_SCHEMA_VIOLATION, kind));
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
    check_rules(decl, &old_rec, &work, &facts)?;
    Ok(work.emit_stored(&decl.names(), decl.declares_ref()))
}

fn same_field(a: &Field, b: &Field) -> bool {
    a.name == b.name && a.shape == b.shape && a.values == b.values && a.body == b.body
}

fn first_line_value(f: &Field) -> Vec<u8> {
    f.values.first().cloned().unwrap_or_default()
}

fn field_present(work: &Record, name: &[u8]) -> bool {
    let Some(f) = work.field(name) else {
        return false;
    };
    match f.shape {
        Shape::Block => !f.body.is_empty(),
        Shape::Line => f.values.iter().any(|v| !v.is_empty()),
    }
}

/// The first status move from `old` to `new` whose needs are met: `Ok(move)` when one admits the
/// change, the missing need of the first matching move when none does, or `None` when no move
/// lists the change at all.
fn find_move<'a>(
    decl: &'a Decl,
    create: bool,
    old: &[u8],
    new: &[u8],
    work: &Record,
    facts: &ChangeFacts<'_>,
) -> Result<Option<&'a Move>, Vec<u8>> {
    let mut matched: Vec<&Move> = Vec::new();
    for m in &decl.moves {
        let from_ok = if create {
            m.create
        } else {
            !m.create && m.from.iter().any(|x| x == old)
        };
        if from_ok && m.to.iter().any(|x| x == new) {
            matched.push(m);
        }
    }
    if matched.is_empty() {
        return Ok(None);
    }
    let need_met = |need: &[u8]| -> bool {
        if need == b"how" {
            matches!(
                facts.how,
                Some(Change::Changed | Change::Wrong | Change::NotSaid)
            )
        } else if need == b"why" {
            facts.why.is_some_and(|w| !w.is_empty()) || facts.how == Some(Change::NotSaid)
        } else {
            field_present(work, need)
        }
    };
    let mut first_missing: Option<Vec<u8>> = None;
    for m in matched {
        let missing = m.needs.iter().find(|n| !need_met(n));
        if let Some(miss) = missing {
            if first_missing.is_none() {
                first_missing = Some(miss.clone());
            }
        } else {
            return Ok(Some(m));
        }
    }
    Err(first_missing.unwrap_or_default())
}

/// Whether a status move taken by this write from the old record to the new one names `field` in
/// its `needs`: a never field so named is filled by the move itself (finding replace writing
/// `successor`), while a direct change of the field with its status standing still refuses.
fn moved_sets_field(decl: &Decl, old: &Record, work: &Record, field: &[u8]) -> bool {
    for status in decl.status_fields() {
        let old_val = old.field(&status).map(first_line_value).unwrap_or_default();
        let new_val = work
            .field(&status)
            .map(first_line_value)
            .unwrap_or_default();
        if old_val == new_val {
            continue;
        }
        if decl.moves.iter().any(|m| {
            !m.create
                && m.from.contains(&old_val)
                && m.to.contains(&new_val)
                && m.needs.iter().any(|n| n == field)
        }) {
            return true;
        }
    }
    false
}

fn check_rules(
    decl: &Decl,
    old: &Record,
    work: &Record,
    facts: &ChangeFacts<'_>,
) -> Result<(), FieldFail> {
    let create = old.fields.is_empty();
    if !create {
        for fd in &decl.fields {
            if !fd.never {
                continue;
            }
            let before = old.field(&fd.name);
            let after = work.field(&fd.name);
            let equal = match (before, after) {
                (Some(a), Some(b)) => {
                    if fd.name == b"ref" && !fd.list {
                        a.shape == b.shape && a.values.first() == b.values.first()
                    } else {
                        same_field(a, b)
                    }
                }
                (None, None) => true,
                _ => false,
            };
            if !equal && !moved_sets_field(decl, old, work, &fd.name) {
                return Err(field_fail(
                    ERR_SCHEMA_VIOLATION,
                    StoreTextKind::NeverFieldChanged {
                        field: fd.name.clone(),
                        container: decl.container.clone(),
                    },
                ));
            }
        }
    }
    for status in decl.status_fields() {
        let old_val = old.field(&status).map(first_line_value).unwrap_or_default();
        let new_val = work
            .field(&status)
            .map(first_line_value)
            .unwrap_or_default();
        if create {
            if new_val.is_empty() {
                continue;
            }
            match find_move(decl, true, &[], &new_val, work, facts) {
                Ok(Some(_)) => {}
                Ok(None) => {
                    return Err(field_fail(
                        ERR_INVALID_TRANSITION,
                        StoreTextKind::MoveRefused {
                            from: b"none".to_vec(),
                            to: new_val,
                            container: decl.container.clone(),
                        },
                    ));
                }
                Err(missing) => {
                    let name = decl
                        .moves
                        .iter()
                        .find(|m| m.create && m.to.contains(&new_val))
                        .map(|m| m.name.clone())
                        .unwrap_or_default();
                    return Err(field_fail(
                        ERR_INVALID_TRANSITION,
                        StoreTextKind::MoveNeedsField {
                            move_name: name,
                            field: missing,
                        },
                    ));
                }
            }
        } else {
            if old_val == new_val {
                continue;
            }
            if old_val.is_empty() {
                return Err(field_fail(
                    ERR_INVALID_TRANSITION,
                    StoreTextKind::MoveRefused {
                        from: b"none".to_vec(),
                        to: new_val,
                        container: decl.container.clone(),
                    },
                ));
            }
            match find_move(decl, false, &old_val, &new_val, work, facts) {
                Ok(Some(_)) => {}
                Ok(None) => {
                    return Err(field_fail(
                        ERR_INVALID_TRANSITION,
                        StoreTextKind::MoveRefused {
                            from: old_val,
                            to: new_val,
                            container: decl.container.clone(),
                        },
                    ));
                }
                Err(missing) => {
                    let name = decl
                        .moves
                        .iter()
                        .find(|m| !m.create && m.from.contains(&old_val) && m.to.contains(&new_val))
                        .map(|m| m.name.clone())
                        .unwrap_or_default();
                    return Err(field_fail(
                        ERR_INVALID_TRANSITION,
                        StoreTextKind::MoveNeedsField {
                            move_name: name,
                            field: missing,
                        },
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Check a removal against the third declaration rule: a container whose declaration says
/// `remove: "never"` refuses removal with `ERR_INVALID_TRANSITION`; absent (retired) and `free`
/// both admit removal, the declaration deciding only what becomes of the removed name.
///
/// # Errors
///
/// Returns `ERR_INVALID_TRANSITION` with `KindNeverRemoved` naming the container.
pub fn removal_check(decl: &Decl, container: &[u8]) -> Result<(), FieldFail> {
    if !decl.remove_never() {
        return Ok(());
    }
    let name = if container.is_empty() {
        decl.container.clone()
    } else {
        container.to_vec()
    };
    Err(StoreTextError::new(
        ERR_INVALID_TRANSITION,
        StoreTextKind::KindNeverRemoved { container: name },
    ))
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
    Ok(work.emit_stored(&decl.names(), decl.declares_ref()))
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
        let count = if fd.name == b"ref" && decl.declares_ref() {
            usize::from(!f.values.is_empty())
        } else {
            f.values.len()
        };
        if !fd.list && count > 1 {
            out.push(StoreViolation::Count {
                field: fd.name.clone(),
                count,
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
        for allowed in [
            "json: optional line",
            "limit: optional line",
            "type: optional line",
            "mode: optional line",
            "container: optional line",
            "id: optional line",
            "unset: optional line",
            "stdin: optional line",
        ] {
            let b: Vec<&[u8]> = vec![allowed.as_bytes()];
            assert!(decl_check(&b).is_ok(), "{allowed} should be allowed");
        }
        assert_eq!(
            kind("ref: optional line"),
            StoreTextKind::FieldGrammar {
                field: b"ref".to_vec()
            }
        );
        assert!(decl_check(&[b"ref: required line"]).is_ok());
        assert_eq!(
            kind("ref: required line list"),
            StoreTextKind::FieldGrammar {
                field: b"ref".to_vec()
            }
        );
        assert_eq!(
            kind("add-x: optional line"),
            StoreTextKind::FieldReserved {
                field: b"add-x".to_vec()
            }
        );
        assert_eq!(
            kind("remove-x: optional line"),
            StoreTextKind::FieldReserved {
                field: b"remove-x".to_vec()
            }
        );
        assert_eq!(
            kind("_born: optional line"),
            StoreTextKind::FieldNameShape {
                field: b"_born".to_vec()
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
