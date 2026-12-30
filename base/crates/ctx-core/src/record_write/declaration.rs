//! Declarations as records: every container of a module is one declaration record in the
//! reserved `_decl` area of its module namespace, identified by module, parent, and name, names
//! unique per parent. The record's declared fields are `module`, `parent`, `name`, `description`,
//! `minting`, `fields`, `moves`, and `remove`, in that order, then its mechanical fields. The
//! grammar lives in `store_text`; this module owns the declaration record's shape, its keys, its
//! validation, its canonical emitted bytes, its store alias, and its trace key. Pure: no file,
//! clock, environment, or process.

use crate::contract::ERR_ENTITY_EXISTS;
use crate::job::Caller;
use crate::record_write::mechanical::{Change, MECHANICAL};
use crate::record_write::trace::{build_trace, TraceSpec};
use crate::store_rule::key::{namespace_ok, seg_ok};
use crate::store_text::{
    decl_check, moves_check, parse as parse_record, Decl, Field, FieldDecl, Record, RemovalRule,
    Shape, StoreTextError, StoreTextKind, ERR_SCHEMA_VIOLATION,
};

/// Storage's reserved declaration area at the top of every module namespace.
pub const DECL_AREA: &[u8] = b"_decl";
/// Storage's reserved trace area at the top of every module namespace.
pub const TRACE_AREA: &[u8] = b"_trace";
/// The store module's old declaration address prefix, kept as a read alias.
pub const STORE_CONTAINERS: &[u8] = b"containers";

/// One declaration record of a module: the declared fields in their stored order plus the
/// mechanical fields every record carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclarationRecord {
    pub module: Vec<u8>,
    pub parent: Vec<u8>,
    pub name: Vec<u8>,
    pub description: Vec<u8>,
    pub minting: Vec<u8>,
    pub fields: Vec<Vec<u8>>,
    pub moves: Vec<Vec<u8>>,
    pub remove: Option<Vec<u8>>,
    /// The store declaration's carried owner line, when one stood before the migration.
    pub owner: Option<Vec<u8>>,
    /// The store declaration's carried state line (for example `dropped`), when one stood.
    pub state: Option<Vec<u8>>,
    /// Old declaration lines that fit no carry field, kept as one block of original text.
    pub original: Option<Vec<u8>>,
    /// The four mechanical fields as stored; a parsed declaration carries all four.
    pub mechanical: Vec<Field>,
}

fn missing(field: &[u8]) -> StoreTextError {
    StoreTextError::new(
        ERR_SCHEMA_VIOLATION,
        StoreTextKind::DeclarationMissing {
            field: field.to_vec(),
        },
    )
}

fn one_line(rec: &Record, name: &[u8]) -> Result<Vec<u8>, StoreTextError> {
    let Some(f) = rec.field(name) else {
        return Err(missing(name));
    };
    if f.shape != Shape::Line || f.values.len() != 1 {
        return Err(StoreTextError::new(
            ERR_SCHEMA_VIOLATION,
            StoreTextKind::DeclarationShape {
                field: name.to_vec(),
            },
        ));
    }
    Ok(f.values[0].clone())
}

fn list_lines(rec: &Record, name: &[u8]) -> Result<Vec<Vec<u8>>, StoreTextError> {
    match rec.field(name) {
        None => Ok(Vec::new()),
        Some(f) if f.shape == Shape::Line => Ok(f.values.clone()),
        Some(_) => Err(StoreTextError::new(
            ERR_SCHEMA_VIOLATION,
            StoreTextKind::DeclarationShape {
                field: name.to_vec(),
            },
        )),
    }
}

/// Whether a value is the pinned clock spelling: RFC 3339 in UTC with six fractional digits
/// (`YYYY-MM-DDTHH:MM:SS.ffffffZ`).
fn timestamp_shape_ok(v: &[u8]) -> bool {
    if v.len() != 27 {
        return false;
    }
    let digit = |i: usize| v.get(i).is_some_and(u8::is_ascii_digit);
    let at = |i: usize, c: u8| v.get(i) == Some(&c);
    if !(0..4).all(digit)
        || !at(4, b'-')
        || !(5..=6).all(digit)
        || !at(7, b'-')
        || !(8..=9).all(digit)
        || !at(10, b'T')
        || !(11..=12).all(digit)
        || !at(13, b':')
        || !(14..=15).all(digit)
        || !at(16, b':')
        || !(17..=18).all(digit)
        || !at(19, b'.')
        || !(20..=25).all(digit)
        || !at(26, b'Z')
    {
        return false;
    }
    let num = |from: usize, to: usize| -> u32 {
        v.get(from..to)
            .unwrap_or(&[])
            .iter()
            .fold(0u32, |a, &c| a * 10 + u32::from(c - b'0'))
    };
    let (month, day, hour, minute, second) =
        (num(5, 7), num(8, 10), num(11, 13), num(14, 16), num(17, 19));
    (1..=12).contains(&month)
        && (1..=31).contains(&day)
        && hour <= 23
        && minute <= 59
        && second <= 60
}

impl DeclarationRecord {
    /// A declaration record holding its declared fields and no mechanical fields yet; the shared
    /// write path fills them at birth before [`DeclarationRecord::emit`].
    pub fn new(
        module: &[u8],
        parent: &[u8],
        name: &[u8],
        description: &[u8],
        minting: &[u8],
    ) -> DeclarationRecord {
        DeclarationRecord {
            module: module.to_vec(),
            parent: parent.to_vec(),
            name: name.to_vec(),
            description: description.to_vec(),
            minting: minting.to_vec(),
            fields: Vec::new(),
            moves: Vec::new(),
            remove: None,
            owner: None,
            state: None,
            original: None,
            mechanical: Vec::new(),
        }
    }

    pub fn with_fields(mut self, fields: Vec<Vec<u8>>) -> DeclarationRecord {
        self.fields = fields;
        self
    }

    pub fn with_moves(mut self, moves: Vec<Vec<u8>>) -> DeclarationRecord {
        self.moves = moves;
        self
    }

    pub fn with_remove_never(mut self) -> DeclarationRecord {
        self.remove = Some(b"never".to_vec());
        self
    }

    pub fn with_remove_free(mut self) -> DeclarationRecord {
        self.remove = Some(b"free".to_vec());
        self
    }

    pub fn with_mechanical(mut self, mechanical: Vec<Field>) -> DeclarationRecord {
        self.mechanical = mechanical;
        self
    }

    /// Carry a store declaration's old owner line on the migrated declaration record.
    pub fn with_owner(mut self, owner: Vec<u8>) -> DeclarationRecord {
        self.owner = Some(owner);
        self
    }

    /// Carry a store declaration's old state line on the migrated declaration record.
    pub fn with_state(mut self, state: Vec<u8>) -> DeclarationRecord {
        self.state = Some(state);
        self
    }

    /// Carry old declaration lines that fit no carry field as one block of original text.
    pub fn with_original(mut self, original: Vec<u8>) -> DeclarationRecord {
        self.original = Some(original);
        self
    }

    /// Parse and validate a declaration record's stored bytes.
    ///
    /// # Errors
    ///
    /// Returns `ERR_INVALID_ARGUMENT` for malformed record bytes or grammar lines, and
    /// `ERR_SCHEMA_VIOLATION` for a missing or malformed declaration field.
    pub fn parse(bytes: &[u8]) -> Result<DeclarationRecord, StoreTextError> {
        let rec = parse_record(bytes)?;
        let optional_line = |name: &[u8]| -> Result<Option<Vec<u8>>, StoreTextError> {
            match rec.field(name) {
                None => Ok(None),
                Some(f) if f.shape == Shape::Line && f.values.len() == 1 => {
                    Ok(Some(f.values[0].clone()))
                }
                Some(_) => Err(StoreTextError::new(
                    ERR_SCHEMA_VIOLATION,
                    StoreTextKind::DeclarationShape {
                        field: name.to_vec(),
                    },
                )),
            }
        };
        let owner = optional_line(b"owner")?;
        let state = optional_line(b"state")?;
        let original = match rec.field(b"original") {
            None => None,
            Some(f) if f.shape == Shape::Block => Some(f.body.clone()),
            Some(_) => {
                return Err(StoreTextError::new(
                    ERR_SCHEMA_VIOLATION,
                    StoreTextKind::DeclarationShape {
                        field: b"original".to_vec(),
                    },
                ));
            }
        };
        let module = one_line(&rec, b"module")?;
        if !namespace_ok(&module) {
            return Err(StoreTextError::new(
                ERR_SCHEMA_VIOLATION,
                StoreTextKind::DeclarationModuleShape { module },
            ));
        }
        let parent = one_line(&rec, b"parent")?;
        let name = one_line(&rec, b"name")?;
        check_path(&parent, &name)?;
        let description = one_line(&rec, b"description")?;
        let minting = one_line(&rec, b"minting")?;
        if minting != b"given" && minting != b"generated" {
            return Err(StoreTextError::new(
                ERR_SCHEMA_VIOLATION,
                StoreTextKind::DeclarationMinting { value: minting },
            ));
        }
        let fields = list_lines(&rec, b"fields")?;
        let field_refs: Vec<&[u8]> = fields.iter().map(|l| l.as_slice()).collect();
        decl_check(&field_refs)?;
        let moves = list_lines(&rec, b"moves")?;
        let move_refs: Vec<&[u8]> = moves.iter().map(|l| l.as_slice()).collect();
        moves_check(&move_refs)?;
        let remove = match rec.field(b"remove") {
            None => None,
            Some(f) if f.shape == Shape::Line && f.values.len() == 1 => {
                let value = &f.values[0];
                if !matches!(value.as_slice(), b"never" | b"free") {
                    return Err(StoreTextError::new(
                        ERR_SCHEMA_VIOLATION,
                        StoreTextKind::DeclarationRemove {
                            value: value.clone(),
                        },
                    ));
                }
                Some(value.clone())
            }
            Some(_) => {
                return Err(StoreTextError::new(
                    ERR_SCHEMA_VIOLATION,
                    StoreTextKind::DeclarationShape {
                        field: b"remove".to_vec(),
                    },
                ));
            }
        };
        let mut mechanical = Vec::new();
        for name in MECHANICAL {
            let Some(f) = rec.field(name) else {
                return Err(StoreTextError::new(
                    ERR_SCHEMA_VIOLATION,
                    StoreTextKind::DeclarationMechanicalMissing {
                        field: name.to_vec(),
                    },
                ));
            };
            if f.shape != Shape::Line || f.values.len() != 1 {
                return Err(StoreTextError::new(
                    ERR_SCHEMA_VIOLATION,
                    StoreTextKind::DeclarationShape {
                        field: name.to_vec(),
                    },
                ));
            }
            let value = &f.values[0];
            match name {
                b"_change" => {
                    if !matches!(value.as_slice(), b"changed" | b"wrong" | b"not_said") {
                        return Err(StoreTextError::new(
                            ERR_SCHEMA_VIOLATION,
                            StoreTextKind::DeclarationMechanicalValue {
                                field: name.to_vec(),
                                value: value.clone(),
                            },
                        ));
                    }
                }
                b"_version" => {
                    let ok = std::str::from_utf8(value)
                        .ok()
                        .and_then(|s| s.parse::<u64>().ok())
                        .is_some_and(|n| n >= 1);
                    if !ok {
                        return Err(StoreTextError::new(
                            ERR_SCHEMA_VIOLATION,
                            StoreTextKind::DeclarationMechanicalValue {
                                field: name.to_vec(),
                                value: value.clone(),
                            },
                        ));
                    }
                }
                _ => {
                    if !timestamp_shape_ok(value) {
                        return Err(StoreTextError::new(
                            ERR_SCHEMA_VIOLATION,
                            StoreTextKind::DeclarationMechanicalValue {
                                field: name.to_vec(),
                                value: value.clone(),
                            },
                        ));
                    }
                }
            }
            mechanical.push(f.clone());
        }
        let declared: [&[u8]; 11] = [
            b"module",
            b"parent",
            b"name",
            b"description",
            b"minting",
            b"fields",
            b"moves",
            b"remove",
            b"owner",
            b"state",
            b"original",
        ];
        for f in &rec.fields {
            if !declared.contains(&f.name.as_slice()) && !MECHANICAL.contains(&f.name.as_slice()) {
                return Err(StoreTextError::new(
                    ERR_SCHEMA_VIOLATION,
                    StoreTextKind::DeclarationUnknown {
                        field: f.name.clone(),
                    },
                ));
            }
        }
        Ok(DeclarationRecord {
            module,
            parent,
            name,
            description,
            minting,
            fields,
            moves,
            remove,
            owner,
            state,
            original,
            mechanical,
        })
    }

    /// Parse and validate a declaration record's stored bytes at `module`'s namespace and `key`:
    /// the record's own identity must equal the namespace and key it was read at.
    ///
    /// # Errors
    ///
    /// As [`DeclarationRecord::parse`], plus `DeclarationModuleShape` when the record's module is
    /// not the namespace and `DeclarationPathShape` when its parent and name do not make the key.
    pub fn parse_at(
        module: &[u8],
        key: &[u8],
        bytes: &[u8],
    ) -> Result<DeclarationRecord, StoreTextError> {
        let rec = DeclarationRecord::parse(bytes)?;
        rec.matches_identity(module, key)?;
        Ok(rec)
    }

    /// Check this declaration's identity against the namespace and key it was read at: `module`
    /// must equal the namespace and `key` must equal [`DeclarationRecord::key`].
    ///
    /// # Errors
    ///
    /// Returns `ERR_SCHEMA_VIOLATION` with `DeclarationModuleShape` for a module mismatch and
    /// `DeclarationPathShape` for a key mismatch, or a bad path segment.
    pub fn matches_identity(&self, module: &[u8], key: &[u8]) -> Result<(), StoreTextError> {
        if self.module != module {
            return Err(StoreTextError::new(
                ERR_SCHEMA_VIOLATION,
                StoreTextKind::DeclarationModuleShape {
                    module: self.module.clone(),
                },
            ));
        }
        if key != self.key()? {
            return Err(StoreTextError::new(
                ERR_SCHEMA_VIOLATION,
                StoreTextKind::DeclarationPathShape {
                    value: key.to_vec(),
                },
            ));
        }
        Ok(())
    }

    /// The declaration grammar read as the typed declaration the write rules check, naming the
    /// container so a rule refusal can print its name: the full parent and name path (`unit/note`,
    /// `unit/lane/journal`).
    ///
    /// # Errors
    ///
    /// Returns the first malformed field or move line as the shared grammar's carrier.
    pub fn decl(&self) -> Result<Decl, StoreTextError> {
        let field_refs: Vec<&[u8]> = self.fields.iter().map(|l| l.as_slice()).collect();
        let move_refs: Vec<&[u8]> = self.moves.iter().map(|l| l.as_slice()).collect();
        let mut container = self.parent.clone();
        if !container.is_empty() {
            container.push(b'/');
        }
        container.extend_from_slice(&self.name);
        Ok(
            Decl::parse_declaration(&field_refs, &move_refs, self.remove.as_deref())?
                .with_container(&container),
        )
    }

    /// The declaration's canonical stored bytes: declared fields in order `module`, `parent`,
    /// `name`, `description`, `minting`, `fields`, `moves`, `remove`, then the mechanical fields
    /// in their fixed order.
    pub fn emit(&self) -> Vec<u8> {
        let mut out = Record::default();
        out.fields
            .push(Field::line(b"module", vec![self.module.clone()]));
        out.fields
            .push(Field::line(b"parent", vec![self.parent.clone()]));
        out.fields
            .push(Field::line(b"name", vec![self.name.clone()]));
        out.fields
            .push(Field::line(b"description", vec![self.description.clone()]));
        out.fields
            .push(Field::line(b"minting", vec![self.minting.clone()]));
        for l in &self.fields {
            out.fields.push(Field::line(b"fields", vec![l.clone()]));
        }
        for l in &self.moves {
            out.fields.push(Field::line(b"moves", vec![l.clone()]));
        }
        if let Some(r) = &self.remove {
            out.fields.push(Field::line(b"remove", vec![r.clone()]));
        }
        if let Some(o) = &self.owner {
            out.fields.push(Field::line(b"owner", vec![o.clone()]));
        }
        if let Some(s) = &self.state {
            out.fields.push(Field::line(b"state", vec![s.clone()]));
        }
        if let Some(body) = &self.original {
            out.fields.push(Field::block(b"original", body.clone()));
        }
        for name in MECHANICAL {
            if let Some(f) = self.mechanical.iter().find(|f| f.name == name) {
                out.fields.push(f.clone());
            }
        }
        out.emit(&[])
    }

    /// This declaration's key in its module namespace: `_decl/<name>` at the top level,
    /// `_decl/<parent-path>/<name>` for a child.
    ///
    /// # Errors
    ///
    /// Returns `ERR_SCHEMA_VIOLATION` with `DeclarationPathShape` when a parent or name segment
    /// is not a valid key segment.
    pub fn key(&self) -> Result<Vec<u8>, StoreTextError> {
        declaration_key(&self.parent, &self.name)
    }

    /// This declaration's trace key for a change in place replacing `version`.
    ///
    /// # Errors
    ///
    /// As [`DeclarationRecord::key`].
    pub fn trace_key(&self, version: u64) -> Result<Vec<u8>, StoreTextError> {
        Ok(declaration_trace_key(&self.key()?, version))
    }
}

/// The declaration record's own built-in kind as the typed declaration the shared rules check:
/// `module`, `parent`, `name`, and `minting` never change; `description`, `fields`, `moves`, and
/// `remove` change in place with a trace.
pub fn declaration_kind(container: &[u8]) -> Decl {
    let line = |name: &[u8], required: bool, never: bool| FieldDecl {
        name: name.to_vec(),
        required,
        block: false,
        list: false,
        oneof: None,
        default: None,
        never,
    };
    let list = |name: &[u8]| FieldDecl {
        name: name.to_vec(),
        required: false,
        block: false,
        list: true,
        oneof: None,
        default: None,
        never: false,
    };
    let mut minting = line(b"minting", true, true);
    minting.oneof = Some((
        vec![b"given".to_vec(), b"generated".to_vec()],
        b"given|generated".to_vec(),
    ));
    Decl {
        container: container.to_vec(),
        fields: vec![
            line(b"module", true, true),
            line(b"parent", true, true),
            line(b"name", true, true),
            line(b"description", true, false),
            minting,
            list(b"fields"),
            list(b"moves"),
            line(b"remove", false, false),
        ],
        moves: Vec::new(),
        removal: RemovalRule::Retired,
    }
}

/// One accepted change in place of a declaration record: the version it replaced, the trace key
/// `_trace/_decl/<name>/<version>`, and the exact trace bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclarationChange {
    pub version: u64,
    pub trace_key: Vec<u8>,
    pub trace: Vec<u8>,
}

fn declaration_version(rec: &DeclarationRecord) -> u64 {
    rec.mechanical
        .iter()
        .find(|f| f.name == b"_version")
        .and_then(|f| f.values.first())
        .and_then(|v| std::str::from_utf8(v).ok())
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|n| *n >= 1)
        .unwrap_or(1)
}

fn declaration_line_field<'a>(rec: &'a DeclarationRecord, name: &[u8]) -> Option<&'a [u8]> {
    match name {
        b"module" => Some(&rec.module),
        b"parent" => Some(&rec.parent),
        b"name" => Some(&rec.name),
        b"description" => Some(&rec.description),
        b"minting" => Some(&rec.minting),
        _ => None,
    }
}

fn declaration_content_equal(a: &DeclarationRecord, b: &DeclarationRecord) -> bool {
    a.module == b.module
        && a.parent == b.parent
        && a.name == b.name
        && a.description == b.description
        && a.minting == b.minting
        && a.fields == b.fields
        && a.moves == b.moves
        && a.remove == b.remove
        && a.owner == b.owner
        && a.state == b.state
        && a.original == b.original
}

/// Check one change in place of a declaration record against the declaration kind's own rules:
/// a changed `module`, `parent`, `name`, or `minting` refuses `NeverFieldChanged`; a change of
/// `description`, `fields`, `moves`, `remove`, or a carried line (`owner`, `state`, `original`)
/// answers the declaration's one trace keyed [`declaration_trace_key`] at the version replaced;
/// equal content answers `None`.
///
/// # Errors
///
/// Returns `ERR_SCHEMA_VIOLATION` with `NeverFieldChanged` naming the never field and the
/// declaration key, or a bad path segment from [`DeclarationRecord::key`].
pub fn check_declaration_change(
    old: &DeclarationRecord,
    new: &DeclarationRecord,
    at: &[u8],
    change: Change,
    why: Option<&[u8]>,
    caller: &Caller,
) -> Result<Option<DeclarationChange>, StoreTextError> {
    let key = old.key()?;
    let kind = declaration_kind(&key);
    for fd in &kind.fields {
        if !fd.never {
            continue;
        }
        if declaration_line_field(old, &fd.name) != declaration_line_field(new, &fd.name) {
            return Err(StoreTextError::new(
                ERR_SCHEMA_VIOLATION,
                StoreTextKind::NeverFieldChanged {
                    field: fd.name.clone(),
                    container: key.clone(),
                },
            ));
        }
    }
    if declaration_content_equal(old, new) {
        return Ok(None);
    }
    let version = declaration_version(old);
    let trace_key = declaration_trace_key(&key, version);
    let old_bytes = old.emit();
    let caller = caller.line();
    let spec = TraceSpec {
        module: &old.module,
        record_name: &key,
        version,
        at,
        change,
        why,
        part: None,
        caller: caller.as_deref(),
        unit: None,
        scope: None,
        old_bytes: &old_bytes,
    };
    Ok(Some(DeclarationChange {
        version,
        trace_key,
        trace: build_trace(&spec),
    }))
}

fn check_path(parent: &[u8], name: &[u8]) -> Result<(), StoreTextError> {
    if !seg_ok(name) {
        return Err(StoreTextError::new(
            ERR_SCHEMA_VIOLATION,
            StoreTextKind::DeclarationPathShape {
                value: name.to_vec(),
            },
        ));
    }
    if !parent.is_empty() {
        for seg in parent.split(|&c| c == b'/') {
            if !seg_ok(seg) {
                return Err(StoreTextError::new(
                    ERR_SCHEMA_VIOLATION,
                    StoreTextKind::DeclarationPathShape {
                        value: parent.to_vec(),
                    },
                ));
            }
        }
    }
    Ok(())
}

/// The declaration record key for a container under `parent` (empty at the top level) named
/// `name`: `_decl/<name>` or `_decl/<parent-path>/<name>`.
///
/// # Errors
///
/// Returns `ERR_SCHEMA_VIOLATION` with `DeclarationPathShape` for a bad path segment.
pub fn declaration_key(parent: &[u8], name: &[u8]) -> Result<Vec<u8>, StoreTextError> {
    check_path(parent, name)?;
    let mut out = DECL_AREA.to_vec();
    out.push(b'/');
    if !parent.is_empty() {
        out.extend_from_slice(parent);
        out.push(b'/');
    }
    out.extend_from_slice(name);
    Ok(out)
}

/// The parent path and name a declaration key names: `_decl/<name>` gives `("", name)` and
/// `_decl/<parent-path>/<name>` gives `(parent-path, name)`; `None` outside the `_decl` area.
pub fn parse_declaration_key(key: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let rest = key.strip_prefix(b"_decl/")?;
    let segs: Vec<&[u8]> = rest.split(|&c| c == b'/').collect();
    if segs.is_empty() || segs.iter().any(|s| !seg_ok(s)) {
        return None;
    }
    let name = segs.last()?.to_vec();
    let parent = if segs.len() == 1 {
        Vec::new()
    } else {
        segs[..segs.len() - 1].join(&b'/')
    };
    Some((parent, name))
}

/// The store module's old declaration address `containers/<name>` read as its declaration key
/// `_decl/<name>`; `None` for any other address.
pub fn store_alias_key(address: &[u8]) -> Option<Vec<u8>> {
    let rest = address.strip_prefix(b"containers/")?;
    if !seg_ok(rest) {
        return None;
    }
    let mut out = DECL_AREA.to_vec();
    out.push(b'/');
    out.extend_from_slice(rest);
    Some(out)
}

/// The key a read of a declaration address resolves to in `module`'s namespace: the store
/// module's `containers/<name>` maps to `_decl/<name>`, and a `_decl/...` key names itself.
pub fn declaration_read_key(module: &[u8], address: &[u8]) -> Option<Vec<u8>> {
    if module == b"store" {
        if let Some(k) = store_alias_key(address) {
            return Some(k);
        }
    }
    if address.starts_with(b"_decl/") && parse_declaration_key(address).is_some() {
        return Some(address.to_vec());
    }
    None
}

/// Read a declaration record at an address in `module`'s namespace: the address resolves to its
/// declaration key (the store module's `containers/<name>` alias included), and the record's
/// identity must equal the namespace and key it was read at.
///
/// # Errors
///
/// Returns `ERR_SCHEMA_VIOLATION` with `DeclarationPathShape` when the address names no
/// declaration key, and as [`DeclarationRecord::parse_at`].
pub fn read_declaration_record(
    module: &[u8],
    address: &[u8],
    bytes: &[u8],
) -> Result<DeclarationRecord, StoreTextError> {
    let Some(key) = declaration_read_key(module, address) else {
        return Err(StoreTextError::new(
            ERR_SCHEMA_VIOLATION,
            StoreTextKind::DeclarationPathShape {
                value: address.to_vec(),
            },
        ));
    };
    DeclarationRecord::parse_at(module, &key, bytes)
}

/// The trace key for a change in place of the declaration record at `key` replacing `version`:
/// `_trace/<declaration key>/<version>`.
pub fn declaration_trace_key(key: &[u8], version: u64) -> Vec<u8> {
    let mut out = TRACE_AREA.to_vec();
    out.push(b'/');
    out.extend_from_slice(key);
    out.push(b'/');
    out.extend_from_slice(version.to_string().as_bytes());
    out
}

/// Names are unique per parent in a module: a list of declaration records holding two with the
/// same module, parent, and name refuses.
///
/// # Errors
///
/// Returns `ERR_ENTITY_EXISTS` with `DeclarationDuplicate` naming the repeated identity.
pub fn check_unique_per_parent(decls: &[DeclarationRecord]) -> Result<(), StoreTextError> {
    for (i, a) in decls.iter().enumerate() {
        for b in &decls[i + 1..] {
            if a.module == b.module && a.parent == b.parent && a.name == b.name {
                return Err(StoreTextError::new(
                    ERR_ENTITY_EXISTS,
                    StoreTextKind::DeclarationDuplicate {
                        module: a.module.clone(),
                        parent: a.parent.clone(),
                        name: a.name.clone(),
                    },
                ));
            }
        }
    }
    Ok(())
}
